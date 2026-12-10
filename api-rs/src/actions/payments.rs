use laravel::model::create;
use serde_json::Value;

use crate::models::{Game, Payment};
use crate::services::events::{self, GameEvent};
use crate::services::stripe::{self, CheckoutRequest, CheckoutSession, StripeError};
use crate::support::new_id;

pub struct ReturnUrls<'a> {
    pub origin: Option<&'a str>,
    pub success_url: Option<&'a str>,
    pub cancel_url: Option<&'a str>,
}

/// Open a Stripe Checkout for the game's premium upgrade and record it as a pending payment.
pub async fn checkout(
    game: &Game,
    urls: ReturnUrls<'_>,
) -> laravel::Result<Result<CheckoutSession, StripeError>> {
    let site_url = match urls.origin.filter(|origin| !origin.is_empty()) {
        Some(origin) => origin.to_owned(),
        None => laravel::config()
            .section::<crate::config::services::Site>()
            .url
            .clone(),
    };
    let success_url = non_empty(urls.success_url)
        .unwrap_or(format!("{site_url}/games/{}?checkout=success", game.id));
    let cancel_url = non_empty(urls.cancel_url)
        .unwrap_or(format!("{site_url}/games/{}?checkout=cancel", game.id));

    let session = match stripe::create_checkout_session(CheckoutRequest {
        game_id: &game.id,
        game_name: game.display_name(),
        customer_email: game
            .organizer_email
            .as_deref()
            .filter(|email| !email.is_empty()),
        success_url: &success_url,
        cancel_url: &cancel_url,
    })
    .await
    {
        Ok(session) => session,
        Err(error) => return Ok(Err(error)),
    };

    create!(Payment {
        id: new_id(),
        game_id: &game.id,
        stripe_session_id: &session.id,
        amount_cents: session.amount_total.unwrap_or(0),
        status: Payment::PENDING,
    })
    .await?;

    Ok(Ok(session))
}

/// Handle a verified Stripe event: a completed checkout makes its game premium, once.
pub async fn complete(event: &Value) -> laravel::Result<()> {
    if event["type"] != "checkout.session.completed" {
        return Ok(());
    }

    let session = &event["data"]["object"];
    let Some(session_id) = session["id"].as_str() else {
        return Ok(());
    };
    let game_id = session["metadata"]["game_id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .or_else(|| session["client_reference_id"].as_str());
    let Some(game_id) = game_id else {
        return Ok(());
    };

    let already_completed = Payment::query()
        .filter(Payment::stripe_session_id.eq(session_id) & Payment::status.eq(Payment::COMPLETED))
        .exists()
        .await?;
    if already_completed {
        return Ok(());
    }

    Payment::query()
        .filter(Payment::stripe_session_id.eq(session_id))
        .update()
        .status(Payment::COMPLETED)
        .amount_cents(session["amount_total"].as_i64().unwrap_or(0))
        .await?;
    Game::query()
        .filter(Game::id.eq(game_id))
        .update()
        .premium(true)
        .await?;

    if let Some(game) = Game::find(game_id.to_owned()).await? {
        events::emit(&game.id, GameEvent::GameUpdated, game.sanitize()).await?;
    }

    Ok(())
}

fn non_empty(value: Option<&str>) -> Option<String> {
    value.filter(|value| !value.is_empty()).map(str::to_owned)
}
