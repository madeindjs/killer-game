use laravel::prelude::*;
use serde_json::json;

use crate::actions::players;
use crate::models::{Game, Player};
use crate::support::{AuthToken, Reply, success, text};

/// A player's own view: their current target (once the game started) and who they killed.
#[utoipa::path(get, path = "/players/{id}/status", tag = "Players", summary = "Player Status", description = "Current target (once started) and kills. Requires the player token.", params(("id" = String, Path, description = "Player ID")), responses((status = 200, description = "`{ data: PlayerStatus }`"), (status = 403, description = "You cannot access this endpoint")))]
pub async fn show(Params(id): Params<String>, token: AuthToken) -> Reply {
    let token = token.required()?;

    let player = Player::find(id).await?.ok_or_else(|| text(404, "player not found"))?;
    if !player.is_own_token(Some(token)) {
        return Err(text(403, "You cannot access this endpoint"));
    }

    let kills: Vec<_> = Player::query()
        .filter(Player::killed_by.eq(&player.id))
        .get()
        .await?
        .iter()
        .map(|killed| json!({ "player": killed.sanitize(), "action": killed.action }))
        .collect();

    // Players wait in the lobby until the organizer starts: the chain may still change...
    let game = Game::find(player.game_id.clone()).await?;
    if game.is_none_or(|game| game.started_at.is_none()) {
        return success(json!({ "current": {}, "kills": kills }));
    }

    let current = match players::current_target(&player).await? {
        Some(target) => json!({ "player": target.sanitize(), "action": target.action }),
        None => json!({}),
    };

    success(json!({ "current": current, "kills": kills }))
}
