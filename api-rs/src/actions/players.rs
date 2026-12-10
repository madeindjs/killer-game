use laravel::db;
use laravel::model::create;
use rand::Rng;
use serde_json::Value;

use crate::models::{Game, Player};
use crate::services::events::{self, GameEvent};
use crate::support::{new_id, new_kill_token};

/// SQLite allows a single writer: a transaction that read before another connection wrote retries...
const TRANSACTION_ATTEMPTS: u32 = 5;

pub struct NewPlayer<'a> {
    pub name: &'a str,
    pub action: &'a str,
    pub avatar: Option<Value>,
}

/// Add a player at a random position in the chain, so nobody can guess their target from
/// the order people joined in.
pub async fn create(game: &Game, player: NewPlayer<'_>) -> laravel::Result<Player> {
    let player = db::transaction_with_attempts(TRANSACTION_ATTEMPTS, async |_| {
        let order = reserve_random_order(&game.id).await?;

        create!(Player {
            id: new_id(),
            private_token: new_id(),
            name: player.name,
            action: player.action,
            avatar: avatar_json(player.avatar.as_ref()),
            position: order,
            kill_token: new_kill_token(),
            game_id: &game.id,
        })
        .await
    })
    .await?;

    events::emit(&player.game_id, GameEvent::PlayerCreated, player.sanitize()).await?;

    Ok(player)
}

/// Save the player, swapping positions with whoever held the new one so the chain stays whole.
pub async fn save(player: &Player) -> laravel::Result<Player> {
    let current = Player::find_or_fail(player.id.clone()).await?;

    if current.position != player.position {
        let holder = Player::query()
            .filter(Player::game_id.eq(&player.game_id) & Player::position.eq(player.position))
            .first()
            .await?;

        if let Some(mut holder) = holder {
            holder.position = current.position;
            write(&holder).await?;
        }
    }

    write(player).await
}

/// Write the player's editable columns and tell everyone following the game.
pub async fn write(player: &Player) -> laravel::Result<Player> {
    Player::query()
        .filter(Player::id.eq(&player.id))
        .update()
        .name(player.name.clone())
        .action(player.action.clone())
        .position(player.position)
        .killed_at(player.killed_at.clone())
        .killed_by(player.killed_by.clone())
        .avatar(player.avatar.clone())
        .avatar_image(player.avatar_image.clone())
        .await?;

    let saved = Player::find_or_fail(player.id.clone()).await?;
    events::emit(&saved.game_id, GameEvent::PlayerUpdated, saved.sanitize()).await?;

    Ok(saved)
}

pub async fn delete(player: Player) -> laravel::Result<()> {
    let deleted = player.clone();
    player.delete().await?;

    events::emit(&deleted.game_id, GameEvent::PlayerDeleted, deleted.sanitize()).await
}

/// Randomly reassign the whole chain (Fisher-Yates). Positions are private, so nothing is broadcast:
/// admins refetch the player list.
pub async fn shuffle(game_id: &str) -> laravel::Result<()> {
    db::transaction_with_attempts(TRANSACTION_ATTEMPTS, async |_| {
        let mut ids = Player::query()
            .filter(Player::game_id.eq(game_id))
            .order_by(Player::position)
            .pluck(Player::id)
            .await?;

        fisher_yates(&mut ids);

        for (position, id) in ids.iter().enumerate() {
            Player::query()
                .filter(Player::id.eq(id))
                .update()
                .position(position as i64)
                .await?;
        }

        Ok(())
    })
    .await
}

fn fisher_yates<T>(items: &mut [T]) {
    let mut rng = rand::rng();
    for index in (1..items.len()).rev() {
        let other = rng.random_range(0..=index);
        items.swap(index, other);
    }
}

/// The next alive player after this one in the chain, wrapping around to the start.
pub async fn current_target(player: &Player) -> laravel::Result<Option<Player>> {
    let alive_others = || {
        Player::query()
            .filter(Player::game_id.eq(&player.game_id) & Player::killed_at.is_null() & Player::id.ne(&player.id))
    };

    let next = alive_others()
        .filter(Player::position.gt(player.position))
        .order_by(Player::position)
        .first()
        .await?;
    if next.is_some() {
        return Ok(next);
    }

    alive_others().order_by(Player::position).first().await
}

/// The closest alive player before this one in the chain: the one whose target they are.
pub async fn previous_alive(player: &Player) -> laravel::Result<Option<Player>> {
    let mut visited = vec![player.id.clone()];
    let mut current = player.clone();

    loop {
        let Some(previous) = previous(&current).await? else {
            return Ok(None);
        };
        if visited.contains(&previous.id) {
            return Ok(None);
        }
        if !previous.is_dead() {
            return Ok(Some(previous));
        }

        visited.push(previous.id.clone());
        current = previous;
    }
}

async fn previous(player: &Player) -> laravel::Result<Option<Player>> {
    let previous = Player::query()
        .filter(Player::game_id.eq(&player.game_id) & Player::position.eq(player.position - 1))
        .first()
        .await?;
    if previous.is_some() {
        return Ok(previous);
    }

    Player::query()
        .filter(Player::game_id.eq(&player.game_id))
        .order_by(Player::position.desc())
        .first()
        .await
}

/// Pick a slot before any existing player, or at the end, and shift the following players.
async fn reserve_random_order(game_id: &str) -> laravel::Result<i64> {
    let orders = Player::query()
        .filter(Player::game_id.eq(game_id))
        .order_by(Player::position)
        .pluck(Player::position)
        .await?;

    let slot = rand::rng().random_range(0..=orders.len());
    let Some(&order) = orders.get(slot) else {
        return Ok(orders.last().map_or(0, |last| last + 1));
    };

    Player::query()
        .filter(Player::game_id.eq(game_id) & Player::position.ge(order))
        .increment(Player::position, 1)
        .await?;

    Ok(order)
}

/// Avatars are stored as JSON text, the way Knex wrote the Node API's objects.
pub fn avatar_json(avatar: Option<&Value>) -> Option<String> {
    match avatar? {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}
