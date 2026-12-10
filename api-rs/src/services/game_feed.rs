use futures::{Stream, StreamExt, stream};
use laravel::container::Inject;
use serde_json::{Value, json};
use tokio::sync::broadcast::error::RecvError;

use crate::models::Player;
use crate::services::events::{EventBus, GameEvent};
use crate::services::presence::Presence;

/// What an event stream sends: a `connected` hello, then `{ event, payload }` messages.
#[derive(Debug, Clone, PartialEq)]
pub enum FeedItem {
    Connected,
    Message(Value),
}

/// The player opening the stream, when their id and private token match a player of this game.
pub async fn authenticate(
    game_id: &str,
    player_id: Option<&str>,
    token: Option<&str>,
) -> laravel::Result<Option<String>> {
    let (Some(player_id), Some(token)) = (player_id, token) else {
        return Ok(None);
    };

    let player = Player::find(player_id.to_owned()).await?;

    Ok(player
        .filter(|player| player.game_id == game_id && player.private_token == token)
        .map(|player| player.id))
}

/// Follow a game's events. A listening player stays marked as connected until the stream is
/// dropped, which happens when the client disconnects.
pub async fn listen(
    game_id: &str,
    player_id: Option<String>,
) -> laravel::Result<impl Stream<Item = FeedItem> + Send + use<>> {
    let bus = laravel::resolve::<EventBus>().await?;
    let presence = laravel::resolve::<Presence>().await?;
    let receiver = bus.subscribe();

    let guard = PresenceGuard {
        game_id: game_id.to_owned(),
        player_id,
        bus: bus.clone(),
        presence: presence.clone(),
    };

    // A player coming online is news for everyone, this listener included. Otherwise, only this
    // listener needs to know who is already here...
    let came_online = guard
        .player_id
        .as_ref()
        .is_some_and(|player| presence.connect(game_id, player));
    let mut greeting = vec![FeedItem::Connected];
    if came_online {
        guard.broadcast_presence();
    } else {
        greeting.push(FeedItem::Message(presence_message(&presence, game_id)));
    }

    let game_id = game_id.to_owned();
    let updates = stream::unfold((receiver, guard), move |(mut receiver, guard)| {
        let game_id = game_id.clone();
        async move {
            loop {
                match receiver.recv().await {
                    Ok(broadcast) if broadcast.game_id == game_id => {
                        return Some((FeedItem::Message(broadcast.message()), (receiver, guard)));
                    }
                    Ok(_) => continue,
                    Err(RecvError::Lagged(skipped)) => {
                        tracing::warn!(skipped, "event stream lagged behind");
                        continue;
                    }
                    Err(RecvError::Closed) => return None,
                }
            }
        }
    });

    Ok(stream::iter(greeting).chain(updates))
}

/// Marks the listening player offline once their stream is gone.
struct PresenceGuard {
    game_id: String,
    player_id: Option<String>,
    bus: Inject<EventBus>,
    presence: Inject<Presence>,
}

impl PresenceGuard {
    fn broadcast_presence(&self) {
        self.bus.emit(
            &self.game_id,
            GameEvent::PlayerPresence,
            json!({ "connected_player_ids": self.presence.connected_player_ids(&self.game_id) }),
        );
    }
}

impl Drop for PresenceGuard {
    fn drop(&mut self) {
        if let Some(player_id) = &self.player_id
            && self.presence.disconnect(&self.game_id, player_id)
        {
            self.broadcast_presence();
        }
    }
}

fn presence_message(presence: &Presence, game_id: &str) -> Value {
    json!({
        "event": GameEvent::PlayerPresence,
        "payload": { "connected_player_ids": presence.connected_player_ids(game_id) },
    })
}
