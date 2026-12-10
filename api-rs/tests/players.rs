mod support;

use laravel::testing::prelude::*;
use support::{chain, game, player, reload, start, token};

#[laravel::test]
async fn the_public_sees_a_player_without_secrets(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "alice").await;

    let response = app.get(&format!("/players/{}", alice.id)).await;

    response.assert_ok().assert_json_path("data.name", "alice");
    assert!(response.json()["data"].get("private_token").is_none());
}

#[laravel::test]
async fn a_player_sees_their_own_secrets(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "alice").await;

    app.get(&format!("/players/{}", alice.id))
        .header("authorization", &alice.private_token)
        .await
        .assert_ok()
        .assert_json_path("data.kill_token", alice.kill_token);
}

#[laravel::test]
async fn an_unknown_player_is_not_found(app: Application) {
    app.get("/players/nope")
        .await
        .assert_status(404)
        .assert_see("player not found");
}

#[laravel::test]
async fn the_status_needs_the_players_token(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "alice").await;

    app.get(&format!("/players/{}/status", alice.id))
        .header("authorization", "bad")
        .await
        .assert_status(403);
}

#[laravel::test]
async fn the_target_stays_hidden_until_the_game_starts(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "alice").await;
    player(&game, "bob").await;

    app.get(&format!("/players/{}/status", alice.id))
        .header("authorization", &alice.private_token)
        .await
        .assert_ok()
        .assert_json(json!({ "data": { "current": {}, "kills": [] } }));
}

#[laravel::test]
async fn the_status_reveals_the_target_once_started(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "alice").await;
    let bob = player(&game, "bob").await;
    let carol = player(&game, "carol").await;
    chain(&[&alice, &bob, &carol]).await;
    start(&game).await;

    app.get(&format!("/players/{}/status", carol.id))
        .header("authorization", &carol.private_token)
        .await
        .assert_ok()
        .assert_json_path("data.current.player.name", "alice")
        .assert_json_path("data.current.action", "action of alice");
    let _ = bob;
}

#[laravel::test]
async fn a_kill_needs_the_right_kill_token(app: Application) {
    let game = start(&game("party").await).await;
    let alice = player(&game, "alice").await;
    let bob = player(&game, "bob").await;
    chain(&[&alice, &bob]).await;

    app.post(&format!("/players/{}/kill", bob.id))
        .json(json!({ "kill_token": bob.kill_token + 1000 }))
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "bad kill token" }));
}

#[laravel::test]
async fn the_killer_is_the_previous_alive_player(app: Application) {
    let game = start(&game("party").await).await;
    let alice = player(&game, "alice").await;
    let bob = player(&game, "bob").await;
    let carol = player(&game, "carol").await;
    chain(&[&alice, &bob, &carol]).await;

    app.post(&format!("/players/{}/kill", bob.id))
        .json(json!({ "kill_token": bob.kill_token }))
        .await
        .assert_ok()
        .assert_json(json!({ "success": true }));

    let bob = reload(&bob).await;
    assert!(bob.killed_at.as_deref().is_some_and(|at| at.ends_with('Z')));
    assert_eq!(bob.killed_by, Some(alice.id.clone()));

    app.post(&format!("/players/{}/kill", bob.id))
        .json(json!({ "kill_token": bob.kill_token }))
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "the target is already dead" }));
    let _ = carol;
}

#[laravel::test]
async fn the_last_kill_finishes_the_game(app: Application) -> laravel::Result<()> {
    let game = start(&game("party").await).await;
    let alice = player(&game, "alice").await;
    let bob = player(&game, "bob").await;
    chain(&[&alice, &bob]).await;

    app.post(&format!("/players/{}/kill", bob.id))
        .json(json!({ "kill_token": bob.kill_token.to_string() }))
        .await
        .assert_ok();

    let game = app::models::Game::find_or_fail(game.id).await?;
    assert!(game.finished_at.is_some());

    app.post(&format!("/players/{}/kill", alice.id))
        .json(json!({ "kill_token": alice.kill_token }))
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "the game is finished" }));

    Ok(())
}

#[laravel::test]
async fn kill_next_needs_the_killers_token(app: Application) {
    let game = start(&game("party").await).await;
    let alice = player(&game, "alice").await;
    let bob = player(&game, "bob").await;

    app.post(&format!("/players/{}/kill-next", alice.id))
        .header("authorization", "bad")
        .json(json!({ "kill_token": bob.kill_token, "target_id": bob.id }))
        .await
        .assert_status(403);
}

#[laravel::test]
async fn kill_next_records_the_kill(app: Application) {
    let game = start(&game("party").await).await;
    let alice = player(&game, "alice").await;
    let bob = player(&game, "bob").await;
    let carol = player(&game, "carol").await;
    chain(&[&alice, &bob, &carol]).await;

    app.post(&format!("/players/{}/kill-next", alice.id))
        .header("authorization", &alice.private_token)
        .json(json!({ "kill_token": bob.kill_token + 1000, "target_id": bob.id }))
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "bad kill token" }));

    app.post(&format!("/players/{}/kill-next", alice.id))
        .header("authorization", &alice.private_token)
        .json(json!({ "kill_token": bob.kill_token, "target_id": bob.id }))
        .await
        .assert_ok()
        .assert_json(json!({ "success": true }));
    assert_eq!(reload(&bob).await.killed_by, Some(alice.id.clone()));

    app.post(&format!("/players/{}/kill-next", alice.id))
        .header("authorization", &alice.private_token)
        .json(json!({ "kill_token": bob.kill_token, "target_id": bob.id }))
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "the target is already dead" }));
    let _ = (carol, token(&game));
}

#[laravel::test]
async fn a_dead_player_cannot_kill(app: Application) {
    let game = start(&game("party").await).await;
    let alice = player(&game, "alice").await;
    let bob = player(&game, "bob").await;
    let carol = player(&game, "carol").await;
    chain(&[&alice, &bob, &carol]).await;

    app.post(&format!("/players/{}/kill", bob.id))
        .json(json!({ "kill_token": bob.kill_token }))
        .await
        .assert_ok();

    app.post(&format!("/players/{}/kill-next", bob.id))
        .header("authorization", &bob.private_token)
        .json(json!({ "kill_token": carol.kill_token, "target_id": carol.id }))
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "Player cannot kill because he's dead" }));
}
