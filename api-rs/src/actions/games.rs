use laravel::db;
use laravel::model::create;

use crate::models::{Game, Player};
use crate::services::events::{self, GameEvent};
use crate::support::{new_id, random_name, slugify};

/// SQLite allows a single writer: a transaction that read before another connection wrote retries...
const TRANSACTION_ATTEMPTS: u32 = 5;

pub async fn create(name: &str, organizer_email: Option<&str>) -> laravel::Result<Game> {
    let game = create!(Game {
        id: new_id(),
        private_token: new_id(),
        name: name,
        slug: unique_slug(name).await?,
        organizer_email: organizer_email.map(str::to_owned),
    })
    .await?;

    events::emit(&game.id, GameEvent::GameCreated, game.sanitize()).await?;

    Ok(game)
}

/// Save the game's name and dates, and tell everyone following it.
pub async fn save(game: &mut Game) -> laravel::Result<()> {
    Game::query()
        .filter(Game::id.eq(&game.id))
        .update()
        .name(game.name.clone())
        .started_at(game.started_at.clone())
        .finished_at(game.finished_at.clone())
        .await?;

    *game = Game::find_or_fail(game.id.clone()).await?;
    events::emit(&game.id, GameEvent::GameUpdated, game.sanitize()).await
}

pub async fn delete(game: Game) -> laravel::Result<()> {
    let game_id = game.id.clone();
    let deleted = game.clone();

    db::transaction_with_attempts(TRANSACTION_ATTEMPTS, async |_| {
        Player::query().filter(Player::game_id.eq(&game_id)).delete().await?;
        Game::query().filter(Game::id.eq(&game_id)).delete().await?;

        Ok(())
    })
    .await?;

    events::emit(&deleted.id, GameEvent::GameDeleted, deleted.sanitize()).await
}

/// The name as a slug, or a random `adjective-color-animal` one when a game already uses it.
async fn unique_slug(name: &str) -> laravel::Result<String> {
    let slug = slugify(name);
    if Game::query().filter(Game::slug.eq(&slug)).exists().await? {
        return Ok(random_name());
    }

    Ok(slug)
}
