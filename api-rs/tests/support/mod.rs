#![allow(dead_code)]

use app::actions::{games, players};
use app::models::{Game, Player};
use serde_json::json;

pub async fn game(name: &str) -> Game {
    games::create(name, None).await.expect("create game")
}

pub async fn player(game: &Game, name: &str) -> Player {
    players::create(
        game,
        players::NewPlayer {
            name,
            action: &format!("action of {name}"),
            avatar: Some(json!({ "sex": "man" })),
        },
    )
    .await
    .expect("create player")
}

/// Put players in this exact chain order.
pub async fn chain(players: &[&Player]) {
    for (position, player) in players.iter().enumerate() {
        Player::query()
            .filter(Player::id.eq(&player.id))
            .update()
            .position(position as i64)
            .await
            .expect("reorder player");
    }
}

pub async fn start(game: &Game) -> Game {
    Game::query()
        .filter(Game::id.eq(&game.id))
        .update()
        .started_at(Some("2026-06-29T12:00:00.000Z".to_owned()))
        .await
        .expect("start game");

    Game::find_or_fail(game.id.clone())
        .await
        .expect("reload game")
}

pub async fn reload(player: &Player) -> Player {
    Player::find_or_fail(player.id.clone())
        .await
        .expect("reload player")
}

pub fn token(game: &Game) -> String {
    game.private_token.clone().expect("game token")
}
