use laravel::time::ToSpan;
use serde_json::json;

use crate::models::{Game, Player};
use crate::support::{Reply, success};

#[utoipa::path(get, path = "/stats", tag = "Stats", summary = "Application Stats", responses((status = 200, description = "`{ data: ApplicationStats }`")))]
pub async fn show() -> Reply {
    // Kills are ISO strings, so they compare as text like the Node API did...
    let six_months_ago = laravel::now()
        .checked_sub(6.months())
        .map_err(laravel::Error::from)?
        .timestamp()
        .strftime("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();

    let counts = json!({
        "games_created": Game::query().count().await?,
        "games_started": Game::query().filter(Game::started_at.is_not_null()).count().await?,
        "games_finished": Game::query().filter(Game::finished_at.is_not_null()).count().await?,
        "players_eliminated": Player::query().filter(Player::killed_at.is_not_null()).count().await?,
        "players_eliminated_last_6_months": Player::query()
            .filter(Player::killed_at.is_not_null() & Player::killed_at.ge(six_months_ago))
            .count()
            .await?,
    });

    success(json!({ "counts": counts, "version": env!("CARGO_PKG_VERSION") }))
}
