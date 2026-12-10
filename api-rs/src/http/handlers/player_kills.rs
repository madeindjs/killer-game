use laravel::http::Request;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::{kills, players};
use crate::models::{Game, Player};
use crate::support::{AuthToken, Reply, body, empty, error};

/// A target confirms their own death with their kill token: the previous alive player killed them.
#[utoipa::path(post, path = "/players/{id}/kill", tag = "Players", summary = "Kill Player", description = "A target confirms their death with their kill token.", params(("id" = String, Path, description = "Target player ID")), request_body(content = Object, description = "`{ kill_token }`"), responses((status = 200, description = "`{ success: true }`"), (status = 400, description = "bad kill token, already dead, or game finished")))]
pub async fn store(Params(id): Params<String>, request: Request) -> Reply {
    let body = body(&request, &["kill_token"])?;

    let target = Player::find(id).await?.ok_or_else(|| error(404, "target not found"))?;
    if target.is_dead() {
        return Err(error(400, "the target is already dead"));
    }
    if kills::parse_kill_token(&body["kill_token"]) != Some(target.kill_token) {
        return Err(error(400, "bad kill token"));
    }

    let game = Game::find_or_fail(target.game_id.clone()).await?;
    if game.finished_at.is_some() {
        return Err(error(400, "the game is finished"));
    }

    let killer = players::previous_alive(&target)
        .await?
        .ok_or_else(|| error(400, "cannot find the previous player alive"))?;

    kills::record(&game, &target, &killer).await?;

    Ok(Json(json!({ "success": true })).into_response())
}

/// A killer reports a kill with the kill token their target gave them.
#[utoipa::path(post, path = "/players/{id}/kill-next", tag = "Players", summary = "Kill Next Player", description = "A killer reports a kill with their target kill token. Requires the killer token.", params(("id" = String, Path, description = "Killer player ID")), request_body(content = Object, description = "`{ kill_token, target_id }`"), responses((status = 200, description = "`{ success: true }`"), (status = 400, description = "bad kill token, already dead, or game finished")))]
pub async fn store_next(Params(id): Params<String>, token: AuthToken, request: Request) -> Reply {
    let body = body(&request, &["kill_token", "target_id"])?;

    let killer = Player::find(id).await?.ok_or_else(|| error(404, "player not found"))?;
    if !killer.is_own_token(token.as_deref()) {
        return Err(error(403, "You cannot access this endpoint"));
    }
    if killer.is_dead() {
        return Err(error(400, "Player cannot kill because he's dead"));
    }

    let target_id = body["target_id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .ok_or_else(|| empty(400))?;
    let target = Player::find(target_id.to_owned())
        .await?
        .ok_or_else(|| error(400, "target not found"))?;
    if target.is_dead() {
        return Err(error(400, "the target is already dead"));
    }
    if kills::parse_kill_token(&body["kill_token"]) != Some(target.kill_token) {
        return Err(error(400, "bad kill token"));
    }

    let game = Game::find_or_fail(killer.game_id.clone()).await?;
    if game.finished_at.is_some() {
        return Err(error(400, "the game is finished"));
    }

    kills::record(&game, &target, &killer).await?;

    Ok(Json(json!({ "success": true })).into_response())
}
