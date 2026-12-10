use futures::StreamExt;
use laravel::http::sse::{Event, EventStream};
use laravel::prelude::*;

use crate::models::Game;
use crate::services::game_feed::{self, FeedItem};
use crate::support::{Reply, text};

#[laravel::query]
pub struct Listener {
    pub player_id: Option<String>,
    pub token: Option<String>,
}

/// Server-sent events for a game. Players identify with `player_id` and `token` to show up as
/// connected to everyone else following the game.
#[utoipa::path(get, path = "/games/{id}/sse", tag = "Games", summary = "Subscribe to Game Events", description = "Server-Sent Events stream of game events. Players pass `player_id` and `token` to be marked as connected (`PlayerPresence` events).", params(("id" = String, Path, description = "Game ID or slug"), ("player_id" = Option<String>, Query, description = "Listening player"), ("token" = Option<String>, Query, description = "Private token of the player")), responses((status = 200, description = "text/event-stream of `{ event, payload }` JSON messages"), (status = 404, description = "game not found")))]
pub async fn show(Params(id): Params<String>, Query(listener): Query<Listener>) -> Reply {
    let game = Game::find_by_id_or_slug(&id)
        .await?
        .ok_or_else(|| text(404, "game not found"))?;

    let player_id = game_feed::authenticate(&game.id, listener.player_id.as_deref(), listener.token.as_deref()).await?;
    tracing::info!(game_id = %game.id, "Start SSE");

    let events = game_feed::listen(&game.id, player_id).await?.map(|item| match item {
        FeedItem::Connected => Event::new("connected", ""),
        FeedItem::Message(message) => Event::message(message.to_string()),
    });

    Ok(EventStream::new(events).without_end_event().into_response())
}
