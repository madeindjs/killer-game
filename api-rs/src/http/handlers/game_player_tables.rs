use laravel::prelude::*;
use serde_json::json;

use crate::models::{Game, Player};
use crate::support::{AuthToken, Rejection, Reply, success, text};

#[laravel::query]
pub struct TableOptions {
    #[serde(rename = "displayAllPlayers")]
    pub display_all_players: Option<String>,
}

/// Who targets whom, for the organizer: each shown player with the next shown player in the chain.
#[utoipa::path(get, path = "/games/{id}/players/table", tag = "Players", summary = "Players Table", description = "Who targets whom. Requires the admin token.", params(("id" = String, Path, description = "Game ID or slug"), ("displayAllPlayers" = Option<String>, Query, description = "Include dead players")), responses((status = 200, description = "`{ data: GamePlayersTable }`")))]
pub async fn show(Params(id): Params<String>, token: AuthToken, Query(options): Query<TableOptions>) -> Reply {
    let token = token.required()?;

    let game = Game::find_by_id_or_slug(&id)
        .await?
        .ok_or_else(|| text(404, "game not found"))?;
    if !game.is_admin_token(Some(token)) {
        return Err(Rejection::Answer(
            (StatusCode::FORBIDDEN, Json(json!({}))).into_response(),
        ));
    }

    let display_all = options.display_all_players.is_some_and(|value| !value.is_empty());
    let players = Player::query()
        .filter(Player::game_id.eq(&game.id))
        .order_by(Player::name)
        .get()
        .await?;
    let shown: Vec<&Player> = players
        .iter()
        .filter(|player| display_all || !player.is_dead())
        .collect();

    let table: Vec<_> = shown
        .iter()
        .filter_map(|player| {
            let target = next_shown(&shown, player.position)?;
            Some(json!({ "player": player, "target": target, "action": target.action }))
        })
        .collect();

    success(table)
}

/// The shown player at the next position, skipping gaps and wrapping around the chain.
fn next_shown<'a>(shown: &[&'a Player], position: i64) -> Option<&'a Player> {
    let mut later: Vec<&&Player> = shown.iter().filter(|player| player.position > position).collect();
    later.sort_by_key(|player| player.position);
    if let Some(next) = later.first() {
        return Some(**next);
    }

    shown.iter().min_by_key(|player| player.position).copied()
}
