use laravel::http::client;

use crate::config::services::{Ntfy, Site};
use crate::models::Game;

/// Post a message to the team's ntfy.sh topic, without ever failing the caller.
pub async fn notify(message: impl Into<String>) {
    let Some(topic) = topic() else {
        return;
    };

    let result = client::post(format!("https://ntfy.sh/{topic}"))
        .body(message.into(), "text/plain")
        .await;
    if let Err(error) = result {
        tracing::warn!(%error, "ntfy notification failed");
    }
}

pub async fn game_started(game: &Game, players: usize) {
    notify(format!(
        "[GAME] started with {players} players - {}",
        admin_url(game)
    ))
    .await;
}

pub async fn game_finished(game: &Game, players: usize) {
    notify(format!(
        "[GAME] finished with {players} players - {}",
        admin_url(game)
    ))
    .await;
}

/// Matches the Node API: the topic is `the-killer-online-v2_<env>` in `local` and `production`.
fn topic() -> Option<String> {
    let config = laravel::config();
    if let Some(topic) = &config.section::<Ntfy>().topic {
        return Some(topic.clone());
    }

    match config.app.env.as_str() {
        "production" => Some("the-killer-online-v2_production".to_owned()),
        "local" => Some("the-killer-online-v2_development".to_owned()),
        _ => None,
    }
}

fn admin_url(game: &Game) -> String {
    let config = laravel::config();
    let site = &config.section::<Site>().url;
    let token = game.private_token.as_deref().unwrap_or_default();

    format!("{site}/en/games/{}?password={token}", game.id)
}
