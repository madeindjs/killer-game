use laravel::prelude::*;

use crate::models::{Game, Player};
use crate::support::{AuthToken, Reply, success, text};

pub async fn show(Params(id): Params<String>, token: AuthToken) -> Reply {
    let player = Player::find(id)
        .await?
        .ok_or_else(|| text(404, "player not found"))?;
    Game::find(player.game_id.clone())
        .await?
        .ok_or_else(|| text(404, "game not found"))?;

    if !player.is_own_token(token.as_deref()) {
        return success(player.sanitize());
    }

    success(player)
}
