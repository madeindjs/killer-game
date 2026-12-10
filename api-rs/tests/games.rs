mod support;

use app::models::{Game, Player};
use laravel::testing::prelude::*;
use support::{game, player, token};

#[laravel::test]
async fn creating_a_game_requires_a_body(app: Application) {
    app.post("/games").await.assert_status(400);
}

#[laravel::test]
async fn creating_a_game_requires_a_name(app: Application) {
    app.post("/games")
        .json(json!({}))
        .await
        .assert_status(400)
        .assert_json(json!({ "error": "body must have required property 'name'" }));
}

#[laravel::test]
async fn anyone_can_create_a_game(app: Application) -> laravel::Result<()> {
    let response = app
        .post("/games")
        .json(json!({ "name": "My Birthday", "organizer_email": "orga@example.com" }))
        .await;

    response
        .assert_ok()
        .assert_json_path("data.name", "My Birthday")
        .assert_json_path("data.slug", "My-Birthday")
        .assert_json_path("data.organizer_email", "orga@example.com")
        .assert_json_path("data.premium", false);
    let id = response.json()["data"]["id"].as_str().unwrap().to_owned();
    let game = Game::find_or_fail(id).await?;
    assert!(game.private_token.is_some());

    Ok(())
}

#[laravel::test]
async fn a_taken_slug_gets_a_random_one(app: Application) {
    game("party").await;

    let response = app.post("/games").json(json!({ "name": "party" })).await;

    let slug = response.json()["data"]["slug"].as_str().unwrap().to_owned();
    assert_ne!(slug, "party");
    assert_eq!(slug.split('-').count(), 3);
}

#[laravel::test]
async fn the_public_sees_a_game_without_its_token(app: Application) {
    let game = game("party").await;

    let response = app.get(&format!("/games/{}", game.id)).await;

    response.assert_ok().assert_json_path("data.name", "party");
    assert!(response.json()["data"].get("private_token").is_none());
}

#[laravel::test]
async fn the_admin_sees_the_whole_game_by_slug(app: Application) {
    let game = game("party").await;

    app.get("/games/party")
        .header("authorization", token(&game))
        .await
        .assert_ok()
        .assert_json_path("data.private_token", token(&game).as_str());
}

#[laravel::test]
async fn an_unknown_game_is_not_found(app: Application) {
    app.get("/games/nope")
        .await
        .assert_status(404)
        .assert_see("game not found");
}

#[laravel::test]
async fn updating_a_game_requires_the_admin_token(app: Application) {
    let game = game("party").await;
    let url = format!("/games/{}", game.id);

    app.put(&url)
        .json(json!({ "name": "renamed" }))
        .await
        .assert_status(400);
    app.put(&url)
        .header("authorization", "invalid-token")
        .json(json!({ "name": "renamed" }))
        .await
        .assert_status(403)
        .assert_json(json!({ "error": "token invalid" }));
}

#[laravel::test]
async fn updating_a_game_requires_a_name(app: Application) {
    let game = game("party").await;

    app.put(&format!("/games/{}", game.id))
        .header("authorization", token(&game))
        .json(json!({}))
        .await
        .assert_status(400);
}

#[laravel::test]
async fn updating_an_unknown_game_is_not_found(app: Application) {
    app.put("/games/nope")
        .header("authorization", "token")
        .json(json!({ "name": "renamed" }))
        .await
        .assert_status(404);
}

#[laravel::test]
async fn the_admin_renames_a_game_by_slug(app: Application) -> laravel::Result<()> {
    let game = game("party").await;

    app.put("/games/party")
        .header("authorization", token(&game))
        .json(json!({ "name": "renamed" }))
        .await
        .assert_ok()
        .assert_json_path("data.name", "renamed");

    assert_eq!(
        Game::find_or_fail(game.id).await?.name.as_deref(),
        Some("renamed")
    );

    Ok(())
}

#[laravel::test]
async fn a_game_needs_two_players_to_start(app: Application) {
    let game = game("party").await;
    player(&game, "alice").await;

    app.put(&format!("/games/{}", game.id))
        .header("authorization", token(&game))
        .json(json!({ "name": "party", "started_at": "2026-06-29T12:00:00.000Z" }))
        .await
        .assert_status(403)
        .assert_json_path(
            "error.started_at",
            "game can't be started because there is no enough players",
        );
}

#[laravel::test]
async fn a_game_starts_with_two_players(app: Application) {
    let game = game("party").await;
    player(&game, "alice").await;
    player(&game, "bob").await;

    app.put(&format!("/games/{}", game.id))
        .header("authorization", token(&game))
        .json(json!({ "name": "party", "started_at": "2026-06-29T12:00:00.000Z" }))
        .await
        .assert_ok()
        .assert_json_path("data.started_at", "2026-06-29T12:00:00.000Z");
}

#[laravel::test]
async fn starting_without_shuffle_keeps_the_chain(app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    let mut ids = Vec::new();
    for name in ["a", "b", "c", "d", "e", "f"] {
        ids.push(player(&game, name).await.id);
    }
    let before = chain_ids(&game).await?;

    app.put(&format!("/games/{}", game.id))
        .header("authorization", token(&game))
        .json(json!({ "name": "party", "started_at": "2026-06-29T12:00:00.000Z" }))
        .await
        .assert_ok();

    assert_eq!(chain_ids(&game).await?, before);

    Ok(())
}

#[laravel::test]
async fn starting_with_shuffle_keeps_a_valid_chain(app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    for name in ["a", "b", "c", "d", "e", "f"] {
        player(&game, name).await;
    }

    app.put(&format!("/games/{}", game.id))
        .header("authorization", token(&game))
        .json(json!({ "name": "party", "started_at": "2026-06-29T12:00:00.000Z", "shuffle": true }))
        .await
        .assert_ok();

    let orders = Player::query()
        .filter(Player::game_id.eq(&game.id))
        .order_by(Player::position)
        .pluck(Player::position)
        .await?;
    assert_eq!(orders, vec![0, 1, 2, 3, 4, 5]);

    Ok(())
}

#[laravel::test]
async fn deleting_a_game_requires_the_admin_token(app: Application) {
    let game = game("party").await;
    let url = format!("/games/{}", game.id);

    app.delete(&url).await.assert_status(400);
    app.delete(&url)
        .header("authorization", "bad")
        .await
        .assert_status(403)
        .assert_see("token invalid");
}

#[laravel::test]
async fn the_admin_deletes_a_game_and_its_players(app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    player(&game, "alice").await;

    app.delete(&format!("/games/{}", game.id))
        .header("authorization", token(&game))
        .await
        .assert_ok()
        .assert_json(json!({ "status": "success" }));

    assert!(Game::find(game.id.clone()).await?.is_none());
    assert_eq!(
        Player::query()
            .filter(Player::game_id.eq(&game.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

async fn chain_ids(game: &Game) -> laravel::Result<Vec<String>> {
    Player::query()
        .filter(Player::game_id.eq(&game.id))
        .order_by(Player::position)
        .pluck(Player::id)
        .await
}

#[laravel::test]
async fn timestamps_use_the_knex_format(app: Application) {
    let response = app.post("/games").json(json!({ "name": "party" })).await;

    let created_at = response.json()["data"]["created_at"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        created_at.len(),
        "2026-12-10 09:30:00".len(),
        "{created_at}"
    );
    assert_eq!(&created_at[10..11], " ");
}
