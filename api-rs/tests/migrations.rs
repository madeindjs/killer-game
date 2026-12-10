use laravel::db;
use laravel::testing::prelude::*;

/// A database the Rust API creates must stay usable by the Node API, whose Knex migrator would
/// otherwise try to create the tables again...
#[laravel::test]
async fn a_fresh_database_records_the_knex_migrations_as_run(_app: Application) -> laravel::Result<()> {
    let names: Vec<String> = db::query!("SELECT name FROM knex_migrations ORDER BY id")
        .select()
        .await?
        .iter()
        .map(|row| row.try_get("name"))
        .collect::<laravel::Result<_>>()?;

    assert_eq!(
        names,
        [
            "20230925210435_create_games.js",
            "20240608152411_add_game_slug.js",
            "20240611065903_migrate_game_actions.js",
            "20240611072133_remove_game_actions.js",
            "20260503200000_add_organizer_email_to_games.js",
            "20260503210000_add_avatar_image_to_players.js",
            "20260708192116_add_premium_to_games.ts",
            "20260708192117_create_payments.ts",
        ]
    );

    let locks: i64 = db::query!("SELECT is_locked FROM knex_migrations_lock")
        .select_one()
        .await?
        .unwrap()
        .try_get("is_locked")?;
    assert_eq!(locks, 0);

    Ok(())
}
