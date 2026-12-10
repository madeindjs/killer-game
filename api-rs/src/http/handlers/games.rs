use laravel::http::Request;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::{games, players};
use crate::models::{Game, Player};
use crate::services::ntfy;
use crate::support::{AuthToken, Reply, body, error, success, text};

pub async fn store(request: Request) -> Reply {
    let body = body(&request, &["name"])?;
    let name = body["name"].as_str().unwrap_or_default();
    let organizer_email = body.get("organizer_email").and_then(|email| email.as_str());

    let game = games::create(name, organizer_email).await?;

    success(game)
}

pub async fn show(Params(id): Params<String>, token: AuthToken) -> Reply {
    let game = Game::find_by_id_or_slug(&id)
        .await?
        .ok_or_else(|| text(404, "game not found"))?;

    if !game.is_admin_token(token.as_deref()) {
        return success(game.sanitize());
    }

    success(game)
}

pub async fn update(Params(id): Params<String>, token: AuthToken, request: Request) -> Reply {
    let token = token.required()?;
    let body = body(&request, &["name"])?;

    let mut game = Game::find_by_id_or_slug(&id)
        .await?
        .ok_or_else(|| error(404, "game not found"))?;
    if !game.is_admin_token(Some(token)) {
        return Err(error(403, "token invalid"));
    }

    let was_started = game.started_at.is_some();
    game.name = body["name"].as_str().map(str::to_owned);
    // A missing `started_at` keeps the current one, like Knex ignored `undefined` columns...
    if let Some(started_at) = body.get("started_at") {
        game.started_at = started_at.as_str().map(str::to_owned);
    }

    if game.started_at.is_some() {
        let players = Player::query()
            .filter(Player::game_id.eq(&game.id))
            .count()
            .await?;
        if players < 2 {
            return Err(error(
                403,
                json!({ "started_at": "game can't be started because there is no enough players" }),
            ));
        }

        if !was_started {
            // Shuffle before the update is broadcast, so players fetching their target on
            // `GameUpdated` already get the new chain...
            if body.get("shuffle").and_then(|shuffle| shuffle.as_bool()) == Some(true) {
                players::shuffle(&game.id).await?;
            }
            ntfy::game_started(&game, players as usize).await;
        }
    }

    games::save(&mut game).await?;

    success(game)
}

pub async fn destroy(Params(id): Params<String>, token: AuthToken) -> Reply {
    let token = token.required()?;

    let game = Game::find_by_id_or_slug(&id)
        .await?
        .ok_or_else(|| text(404, "game not found"))?;
    if !game.is_admin_token(Some(token)) {
        return Err(text(403, "token invalid"));
    }

    games::delete(game).await?;

    Ok(Json(json!({ "status": "success" })).into_response())
}
