mod support;

use app::models::Player;
use laravel::testing::prelude::*;
use support::{chain, game, player, reload, start, token};

#[laravel::test]
async fn the_public_lists_players_without_their_secrets(app: Application) {
    let game = game("party").await;
    player(&game, "alice").await;

    let response = app.get(&format!("/games/{}/players", game.id)).await;

    response
        .assert_ok()
        .assert_json_path("data.0.name", "alice");
    let alice = &response.json()["data"][0];
    assert!(alice.get("private_token").is_none());
    assert!(alice.get("action").is_none());
    assert_eq!(alice["avatar_image"], json!(false));
}

#[laravel::test]
async fn the_admin_lists_players_with_their_secrets(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "alice").await;

    app.get(&format!("/games/{}/players", game.id))
        .header("authorization", token(&game))
        .await
        .assert_ok()
        .assert_json_path("data.0.private_token", alice.private_token.as_str())
        .assert_json_path("data.0.action", "action of alice");
}

#[laravel::test]
async fn anyone_joins_a_game(app: Application) -> laravel::Result<()> {
    let game = game("party").await;

    let response = app
        .post(&format!("/games/{}/players", game.id))
        .json(json!({ "name": "alice", "action": "make them sing", "avatar": { "foo": "bar" } }))
        .await;

    response
        .assert_ok()
        .assert_json_path("data.name", "alice")
        .assert_json_path("data.avatar", r#"{"foo":"bar"}"#)
        .assert_json_path("data.order", 0);
    assert!(response.json()["data"]["private_token"].is_string());

    Ok(())
}

#[laravel::test]
async fn joining_requires_a_name_and_an_action(app: Application) {
    let game = game("party").await;

    app.post(&format!("/games/{}/players", game.id))
        .json(json!({ "name": "alice" }))
        .await
        .assert_status(400);
}

#[laravel::test]
async fn nobody_joins_a_started_game(app: Application) {
    let game = start(&game("party").await).await;

    app.post(&format!("/games/{}/players", game.id))
        .json(json!({ "name": "alice", "action": "sing" }))
        .await
        .assert_status(400)
        .assert_see("Cannot add player because game started");
}

#[laravel::test]
async fn players_join_at_a_random_position_in_a_whole_chain(
    _app: Application,
) -> laravel::Result<()> {
    let game = game("party").await;
    for name in ["a", "b", "c", "d", "e"] {
        player(&game, name).await;
    }

    let mut orders = Player::query()
        .filter(Player::game_id.eq(&game.id))
        .pluck(Player::position)
        .await?;
    orders.sort();
    assert_eq!(orders, vec![0, 1, 2, 3, 4]);

    Ok(())
}

#[laravel::test]
async fn a_player_renames_themselves(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "alice").await;

    app.put(&format!("/games/{}/players/{}", game.id, alice.id))
        .header("authorization", &alice.private_token)
        .json(json!({ "name": "renamed", "avatar": null }))
        .await
        .assert_ok()
        .assert_json_path("data.name", "renamed")
        .assert_json_path("data.action", "action of alice")
        .assert_json_path("data.avatar", r#"{"sex":"man"}"#);
}

#[laravel::test]
async fn updating_a_player_requires_a_token(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "alice").await;

    app.put(&format!("/games/{}/players/{}", game.id, alice.id))
        .header("authorization", "bad")
        .json(json!({ "name": "renamed" }))
        .await
        .assert_status(403);
}

#[laravel::test]
async fn moving_a_player_swaps_positions(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "alice").await;
    let bob = player(&game, "bob").await;
    chain(&[&alice, &bob]).await;

    app.put(&format!("/games/{}/players/{}", game.id, bob.id))
        .header("authorization", token(&game))
        .json(json!({ "order": 0, "avatar": { "a": 1 } }))
        .await
        .assert_ok();

    assert_eq!(reload(&alice).await.position, 1);
    assert_eq!(reload(&bob).await.position, 0);
}

#[laravel::test]
async fn only_the_admin_removes_a_player(app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    let alice = player(&game, "alice").await;
    let url = format!("/games/{}/players/{}", game.id, alice.id);

    app.delete(&url).await.assert_status(400);
    app.delete(&url)
        .header("authorization", &alice.private_token)
        .await
        .assert_status(403);
    app.delete(&url)
        .header("authorization", token(&game))
        .await
        .assert_status(202);

    assert!(Player::find(alice.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn the_table_needs_the_admin_token(app: Application) {
    let game = game("party").await;

    app.get(&format!("/games/{}/players/table", game.id))
        .header("authorization", "bad")
        .await
        .assert_status(403);
}

#[laravel::test]
async fn the_table_shows_who_targets_whom(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "player 1").await;
    let bob = player(&game, "player 2").await;
    chain(&[&alice, &bob]).await;

    app.get(&format!("/games/{}/players/table", game.id))
        .header("authorization", token(&game))
        .await
        .assert_ok()
        .assert_json_path("data.0.player.name", "player 1")
        .assert_json_path("data.0.target.name", "player 2")
        .assert_json_path("data.0.action", "action of player 2")
        .assert_json_path("data.1.player.name", "player 2")
        .assert_json_path("data.1.target.name", "player 1");
}

#[laravel::test]
async fn the_table_skips_gaps_in_the_chain(app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    let first = player(&game, "player 1").await;
    let second = player(&game, "player 2").await;
    let third = player(&game, "player 3").await;
    chain(&[&first, &second, &third]).await;
    first.delete().await?;

    let response = app
        .get(&format!("/games/{}/players/table", game.id))
        .header("authorization", token(&game))
        .await;

    response
        .assert_ok()
        .assert_json_path("data.0.target.name", "player 3")
        .assert_json_path("data.1.target.name", "player 2");
    assert_eq!(response.json()["data"].as_array().unwrap().len(), 2);

    Ok(())
}
