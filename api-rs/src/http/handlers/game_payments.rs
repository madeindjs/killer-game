use laravel::http::Request;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::payments::{self, ReturnUrls};
use crate::models::{Game, Payment};
use crate::support::{AuthToken, Reply, body, error, success};

/// Open a Stripe Checkout for the game's one-shot premium upgrade.
#[utoipa::path(post, path = "/games/{id}/payments/checkout", tag = "Payments", summary = "Create checkout session", description = "Open a Stripe Checkout for the premium upgrade. Requires the admin token.", params(("id" = String, Path, description = "Game ID or slug")), request_body(content = Object, description = "`{ origin?, success_url?, cancel_url? }`"), responses((status = 200, description = "`{ data: { checkout_url, session_id } }`"), (status = 400, description = "game is already premium")))]
pub async fn store(Params(id): Params<String>, token: AuthToken, request: Request) -> Reply {
    let token = token.required()?;

    let game = Game::find_by_id_or_slug(&id)
        .await?
        .ok_or_else(|| error(404, "game not found"))?;
    if !game.is_admin_token(Some(token)) {
        return Err(error(403, "token invalid"));
    }
    if game.premium {
        return Err(error(400, "game is already premium"));
    }

    let body = body(&request, &[])?;
    let text = |field: &str| body.get(field).and_then(|value| value.as_str());
    let urls = ReturnUrls {
        origin: text("origin"),
        success_url: text("success_url"),
        cancel_url: text("cancel_url"),
    };

    match payments::checkout(&game, urls).await? {
        Ok(session) => success(json!({ "checkout_url": session.url.unwrap_or_default(), "session_id": session.id })),
        Err(failure) => {
            tracing::error!(%failure, "Failed to create Stripe Checkout session");
            Err(error(500, failure.to_string()))
        }
    }
}

#[utoipa::path(get, path = "/games/{id}/payments/latest", tag = "Payments", summary = "Get latest payment", params(("id" = String, Path, description = "Game ID")), responses((status = 200, description = "`{ data: PaymentRecord }`"), (status = 404, description = "no payment found for this game")))]
pub async fn show(Params(id): Params<String>) -> Reply {
    let payment = Payment::query()
        .filter(Payment::game_id.eq(&id))
        .order_by(Payment::created.desc())
        .first()
        .await?
        .ok_or_else(|| error(404, "no payment found for this game"))?;

    success(payment)
}
