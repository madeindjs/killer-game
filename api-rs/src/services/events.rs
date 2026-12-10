use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::broadcast;

/// The game events the SSE stream sends, named like the Node API's `SubscriberEventNames`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum GameEvent {
    GameCreated,
    GameUpdated,
    GameDeleted,
    PlayerCreated,
    PlayerUpdated,
    PlayerDeleted,
    PlayerPresence,
}

#[derive(Clone, Debug)]
pub struct Broadcast {
    pub game_id: String,
    pub event: GameEvent,
    pub payload: Value,
}

impl Broadcast {
    /// The `{ "event": ..., "payload": ... }` message the frontend parses.
    pub fn message(&self) -> Value {
        json!({ "event": self.event, "payload": self.payload })
    }
}

/// An in-process pub/sub of game events, the equivalent of the Node API's `Subscriber`.
pub struct EventBus {
    sender: broadcast::Sender<Broadcast>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self {
            sender: broadcast::channel(1024).0,
        }
    }
}

impl EventBus {
    pub fn emit(&self, game_id: &str, event: GameEvent, payload: impl Serialize) {
        tracing::debug!(?event, game_id, "emit game event");

        let broadcast = Broadcast {
            game_id: game_id.to_owned(),
            event,
            payload: json!(payload),
        };
        // Nobody listening is fine: events are only for open streams...
        let _ = self.sender.send(broadcast);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Broadcast> {
        self.sender.subscribe()
    }
}

/// Emit an event on the application's bus.
pub async fn emit(game_id: &str, event: GameEvent, payload: impl Serialize) -> laravel::Result<()> {
    laravel::resolve::<EventBus>()
        .await?
        .emit(game_id, event, payload);

    Ok(())
}
