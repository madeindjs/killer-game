mod support;

use app::models::{Game, Payment};
use app::services::stripe;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use support::{game, token};

fn stripe_session() -> serde_json::Value {
    json!({ "id": "cs_test_123", "url": "https://checkout.stripe.com/c/pay/cs_test_123", "amount_total": 999 })
}

fn without_price() -> Application {
    app::testing::configure()
        .with_env("STRIPE_PRICE_ID", "")
        .create()
}

#[laravel::test]
async fn checking_out_an_unknown_game_is_not_found(app: Application) {
    app.post("/games/nope/payments/checkout")
        .header("authorization", "token")
        .await
        .assert_status(404);
}

#[laravel::test]
async fn checking_out_needs_the_admin_token(app: Application) {
    let game = game("party").await;
    let url = format!("/games/{}/payments/checkout", game.id);

    app.post(&url).await.assert_status(400);
    app.post(&url)
        .header("authorization", "bad")
        .await
        .assert_status(403)
        .assert_json(json!({ "error": "token invalid" }));
}

#[laravel::test]
async fn the_admin_opens_a_checkout(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("api.stripe.com/v1/checkout/sessions", stripe_session());
    let game = app::actions::games::create("party", Some("orga@example.com")).await?;

    app.post(&format!("/games/{}/payments/checkout", game.id))
        .header("authorization", token(&game))
        .json(json!({ "success_url": "https://example.com/ok" }))
        .await
        .assert_ok()
        .assert_json(json!({ "data": {
            "checkout_url": "https://checkout.stripe.com/c/pay/cs_test_123",
            "session_id": "cs_test_123",
        } }));

    http.assert_sent(|request| {
        let data = request.data();
        data["line_items[0][price]"] == "price_test_fake"
            && data["success_url"] == "https://example.com/ok"
            && data["cancel_url"]
                == format!(
                    "https://the-killer.online/games/{}?checkout=cancel",
                    game.id
                )
            && data["customer_email"] == "orga@example.com"
            && data["metadata[game_id]"] == game.id.as_str()
    });
    let payment = Payment::first_where(Payment::game_id.eq(&game.id))
        .await?
        .expect("payment");
    assert_eq!(payment.status, "pending");
    assert_eq!(payment.amount_cents, 999);

    Ok(())
}

#[laravel::test]
async fn a_premium_game_cannot_check_out_again(app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    Game::query()
        .filter(Game::id.eq(&game.id))
        .update()
        .premium(true)
        .await?;

    app.post(&format!("/games/{}/payments/checkout", game.id))
        .header("authorization", token(&game))
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "game is already premium" }));

    Ok(())
}

#[laravel::test(app = without_price)]
async fn checking_out_fails_without_a_price(app: Application) {
    let _http = client::fake();
    let game = game("party").await;

    app.post(&format!("/games/{}/payments/checkout", game.id))
        .header("authorization", token(&game))
        .await
        .assert_status(500)
        .assert_json(json!({ "error": "Stripe is not configured (STRIPE_PRICE_ID missing)" }));
}

#[laravel::test]
async fn the_latest_payment_is_shown(app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    let url = format!("/games/{}/payments/latest", game.id);

    app.get(&url).await.assert_status(404);

    create!(Payment {
        id: "pay_1",
        game_id: &game.id,
        stripe_session_id: "cs_1",
    })
    .await?;

    app.get(&url)
        .await
        .assert_ok()
        .assert_json_path("data.stripe_session_id", "cs_1")
        .assert_json_path("data.status", "pending");

    Ok(())
}

#[laravel::test]
async fn the_webhook_needs_a_signature(app: Application) {
    app.post("/stripe/webhook")
        .body("{}")
        .header("content-type", "application/json")
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "missing stripe-signature header" }));

    app.post("/stripe/webhook")
        .body("{}")
        .header("content-type", "application/json")
        .header("stripe-signature", "t=1,v1=bad")
        .await
        .assert_status(400);
}

#[laravel::test]
async fn a_completed_checkout_makes_the_game_premium(app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    create!(Payment {
        id: "pay_1",
        game_id: &game.id,
        stripe_session_id: "cs_1",
    })
    .await?;
    let payload = json!({
        "type": "checkout.session.completed",
        "data": { "object": { "id": "cs_1", "amount_total": 999, "metadata": { "game_id": game.id } } },
    })
    .to_string();

    for _ in 0..2 {
        app.post("/stripe/webhook")
            .body(payload.clone())
            .header("content-type", "application/json")
            .header("stripe-signature", signature(&payload))
            .await
            .assert_ok()
            .assert_json(json!({ "data": { "status": "success" } }));
    }

    assert!(Game::find_or_fail(game.id.clone()).await?.premium);
    let payment = Payment::find_or_fail("pay_1".to_owned()).await?;
    assert_eq!(
        (payment.status.as_str(), payment.amount_cents),
        ("completed", 999)
    );

    Ok(())
}

#[laravel::test]
async fn other_stripe_events_are_ignored(app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    let payload = json!({
        "type": "payment_intent.created",
        "data": { "object": { "id": "pi_1", "metadata": { "game_id": game.id } } },
    })
    .to_string();

    app.post("/stripe/webhook")
        .body(payload.clone())
        .header("content-type", "application/json")
        .header("stripe-signature", signature(&payload))
        .await
        .assert_ok();

    assert!(!Game::find_or_fail(game.id).await?.premium);

    Ok(())
}

fn signature(payload: &str) -> String {
    let timestamp = laravel::now().timestamp().as_second();
    format!(
        "t={timestamp},v1={}",
        stripe::sign(payload.as_bytes(), timestamp, "whsec_test_fake")
    )
}
