use laravel::prelude::*;

use crate::models::{Game, Player};
use crate::support::{AuthToken, Reply, success, text};

#[utoipa::path(get, path = "/players/{id}", tag = "Players", summary = "Get Player", description = "The player token reveals private fields.", params(("id" = String, Path, description = "Player ID")), responses((status = 200, description = "`{ data: PlayerRecord | PlayerRecordSanitized }`"), (status = 404, description = "player not found")))]
pub async fn show(Params(id): Params<String>, token: AuthToken) -> Reply {
    let player = Player::find(id).await?.ok_or_else(|| text(404, "player not found"))?;
    Game::find(player.game_id.clone())
        .await?
        .ok_or_else(|| text(404, "game not found"))?;

    if !player.is_own_token(token.as_deref()) {
        return success(player.sanitize());
    }

    success(player)
}
