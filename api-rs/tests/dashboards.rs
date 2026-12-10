mod support;

use app::models::Player;
use laravel::testing::prelude::*;
use support::{chain, game, player, start, token};

#[laravel::test]
async fn the_dashboard_requires_an_authorization_header(app: Application) {
    let game = game("party").await;

    app.get(&format!("/games/{}/dashboard", game.id))
        .await
        .assert_status(400);
}

#[laravel::test]
async fn anyone_with_a_token_sees_the_dashboard(app: Application) {
    let game = game("party").await;
    for name in ["1", "2", "3"] {
        player(&game, name).await;
    }

    let response = app
        .get(&format!("/games/{}/dashboard", game.id))
        .header("authorization", "not-a-token")
        .await;

    response.assert_ok();
    assert_eq!(
        response.json()["data"]["podium"].as_array().unwrap().len(),
        3
    );
    assert_eq!(
        response.json()["data"]["podium"][0]["player"]["name"],
        "hidden"
    );
}

#[laravel::test]
async fn the_podium_ranks_players_by_kills(app: Application) -> laravel::Result<()> {
    let game = start(&game("party").await).await;
    let first = player(&game, "1").await;
    let second = player(&game, "2").await;
    let third = player(&game, "3").await;
    chain(&[&first, &second, &third]).await;
    Player::query()
        .filter(Player::id.eq(&third.id))
        .update()
        .killed_at(Some("2026-06-29T12:00:00.000Z".to_owned()))
        .killed_by(Some(second.id.clone()))
        .await?;

    let response = app
        .get(&format!("/games/{}/dashboard", game.id))
        .header("authorization", token(&game))
        .await;

    response
        .assert_ok()
        .assert_json_path("data.podium.0.player.name", "2")
        .assert_json_path("data.podium.0.kills.0.name", "3")
        .assert_json_path("data.events.0.player.name", "2")
        .assert_json_path("data.events.0.target.name", "3")
        .assert_json_path("data.events.0.action", "action of 3")
        .assert_json_path("data.events.0.at", "2026-06-29T12:00:00.000Z");

    Ok(())
}

#[laravel::test]
async fn a_player_sees_themselves_and_their_victims(app: Application) -> laravel::Result<()> {
    let game = start(&game("party").await).await;
    let first = player(&game, "1").await;
    let second = player(&game, "2").await;
    Player::query()
        .filter(Player::id.eq(&first.id))
        .update()
        .killed_at(Some("2026-06-29T12:00:00.000Z".to_owned()))
        .killed_by(Some(second.id.clone()))
        .await?;

    let response = app
        .get(&format!("/games/{}/dashboard", game.id))
        .header("authorization", &second.private_token)
        .await;

    response
        .assert_ok()
        .assert_json_path("data.podium.0.player.name", "2")
        .assert_json_path("data.events.0.target.name", "1");

    Ok(())
}
