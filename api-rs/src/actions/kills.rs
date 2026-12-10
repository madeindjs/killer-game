use crate::actions::{games, players};
use crate::models::{Game, Player};
use crate::services::ntfy;
use crate::support::iso_now;

/// Mark the target as killed by the killer, and finish the game when a single player is left.
pub async fn record(game: &Game, target: &Player, killer: &Player) -> laravel::Result<()> {
    let now = iso_now();

    let mut target = target.clone();
    target.killed_at = Some(now.clone());
    target.killed_by = Some(killer.id.clone());
    players::write(&target).await?;

    let everyone = Player::query()
        .filter(Player::game_id.eq(&game.id))
        .get()
        .await?;
    let killed = everyone
        .iter()
        .filter(|player| player.killed_by.is_some())
        .count();

    if killed + 1 == everyone.len() {
        let mut game = game.clone();
        game.finished_at = Some(now);
        games::save(&mut game).await?;
        ntfy::game_finished(&game, everyone.len()).await;
    }

    Ok(())
}

/// Parse a kill token like Fastify's schema coercion did: a number, or a numeric string.
pub fn parse_kill_token(value: &serde_json::Value) -> Option<i64> {
    match value {
        serde_json::Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|float| float as i64)),
        serde_json::Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}
