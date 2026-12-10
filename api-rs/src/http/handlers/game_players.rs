use laravel::http::Request;
use laravel::prelude::*;

use crate::actions::players::{self, NewPlayer};
use crate::models::{Game, Player};
use crate::support::{AuthToken, Reply, body, empty, success, text};

#[utoipa::path(get, path = "/games/{id}/players", tag = "Players", summary = "List Players", description = "Players of a game, by name. The admin token reveals private fields.", params(("id" = String, Path, description = "Game ID or slug")), responses((status = 200, description = "`{ data: PlayerRecord[] | PlayerRecordSanitized[] }`")))]
pub async fn index(Params(id): Params<String>, token: AuthToken) -> Reply {
    let game = Game::find_by_id_or_slug(&id)
        .await?
        .ok_or_else(|| text(404, "game not found"))?;

    let players = Player::query()
        .filter(Player::game_id.eq(&game.id))
        .order_by(Player::name)
        .get()
        .await?;

    if !game.is_admin_token(token.as_deref()) {
        return success(players.iter().map(Player::sanitize).collect::<Vec<_>>());
    }

    success(players)
}

#[utoipa::path(post, path = "/games/{id}/players", tag = "Players", summary = "Join Game", description = "Add a player at a random position in the chain, before the game starts.", params(("id" = String, Path, description = "Game ID or slug")), request_body(content = Object, description = "`{ name, action, avatar? }`"), responses((status = 200, description = "`{ data: PlayerRecord }`"), (status = 400, description = "game already started")))]
pub async fn store(Params(id): Params<String>, request: Request) -> Reply {
    let body = body(&request, &["name", "action"])?;

    let game = Game::find_by_id_or_slug(&id)
        .await?
        .ok_or_else(|| text(404, "game not found"))?;
    if game.started_at.is_some() {
        return Err(text(400, "Cannot add player because game started"));
    }

    let player = players::create(
        &game,
        NewPlayer {
            name: body["name"].as_str().unwrap_or_default(),
            action: body["action"].as_str().unwrap_or_default(),
            avatar: body.get("avatar").cloned(),
        },
    )
    .await?;

    success(player)
}

#[utoipa::path(put, path = "/games/{gameId}/players/{playerId}", tag = "Players", summary = "Update Player", description = "Update a player (moving them swaps positions). Requires the player or admin token.", params(("gameId" = String, Path, description = "Game ID"), ("playerId" = String, Path, description = "Player ID")), request_body(content = Object, description = "`{ name?, action?, avatar?, order? }`"), responses((status = 200, description = "`{ data: PlayerRecord }`"), (status = 403, description = "token invalid")))]
pub async fn update(
    Params((game_id, player_id)): Params<(String, String)>,
    token: AuthToken,
    request: Request,
) -> Reply {
    let body = body(&request, &[])?;

    let game = Game::find(game_id).await?.ok_or_else(|| text(404, "game not found"))?;
    let mut player = Player::find(player_id)
        .await?
        .ok_or_else(|| text(404, "player not found"))?;
    if !player.is_own_token(token.as_deref()) && !game.is_admin_token(token.as_deref()) {
        return Err(text(403, "token invalid"));
    }

    if let Some(name) = body.get("name").and_then(|name| name.as_str()) {
        player.name = name.to_owned();
    }
    if let Some(action) = body.get("action").and_then(|action| action.as_str()) {
        player.action = Some(action.to_owned());
    }
    if let Some(avatar) = body.get("avatar").filter(|avatar| !avatar.is_null()) {
        player.avatar = players::avatar_json(Some(avatar));
    }
    if let Some(order) = body.get("order").and_then(|order| order.as_i64()) {
        player.position = order;
    }

    let player = players::save(&player).await?;

    success(player)
}

#[utoipa::path(delete, path = "/games/{gameId}/players/{playerId}", tag = "Players", summary = "Remove Player", description = "Remove a player. Requires the admin token.", params(("gameId" = String, Path, description = "Game ID"), ("playerId" = String, Path, description = "Player ID")), responses((status = 202, description = "Removed"), (status = 403, description = "token invalid")))]
pub async fn destroy(Params((game_id, player_id)): Params<(String, String)>, token: AuthToken) -> Reply {
    let token = token.required()?;

    let game = Game::find(game_id).await?.ok_or_else(|| text(404, "game not found"))?;
    let player = Player::find(player_id)
        .await?
        .ok_or_else(|| text(404, "player not found"))?;
    // Only the organizer may remove players: the Node API never loaded the player's token here...
    if !game.is_admin_token(Some(token)) {
        return Err(text(403, "token invalid"));
    }

    players::delete(player).await?;

    Err(empty(202))
}
