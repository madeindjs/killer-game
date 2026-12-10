use laravel::db::Transaction;

/// The schema the Node API's Knex migrations build, so both backends can share one SQLite file.
/// Every statement is a no-op on a database Knex already migrated...
const STATEMENTS: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `games` (`id` char(36) not null, `name` text, `started_at` datetime null, `finished_at` datetime null, `private_token` char(36), `created_at` datetime not null default CURRENT_TIMESTAMP, `updated_at` datetime not null default CURRENT_TIMESTAMP, `slug` varchar(255), `organizer_email` text null, `premium` boolean not null default '0', primary key (`id`))",
    "CREATE UNIQUE INDEX IF NOT EXISTS `games_private_token_unique` on `games` (`private_token`)",
    "CREATE UNIQUE INDEX IF NOT EXISTS `games_slug_unique` on `games` (`slug`)",
    "CREATE TABLE IF NOT EXISTS `players` (`id` char(36) NOT NULL, `name` text NOT NULL, `private_token` char(36) NOT NULL, `order` integer NOT NULL, `killed_at` datetime NULL, `kill_token` integer NOT NULL, `killed_by` char(36), `game_id` char(36) NOT NULL, `avatar` json, `created_at` datetime NOT NULL DEFAULT CURRENT_TIMESTAMP, `updated_at` datetime NOT NULL DEFAULT CURRENT_TIMESTAMP, `action` varchar(255), `avatar_image` blob, FOREIGN KEY (`killed_by`) REFERENCES `players` (`id`) ON DELETE SET NULL, FOREIGN KEY (`game_id`) REFERENCES `games` (`id`) ON DELETE CASCADE, PRIMARY KEY (`id`))",
    "CREATE UNIQUE INDEX IF NOT EXISTS `players_private_token_unique` on `players` (`private_token`)",
    "CREATE TABLE IF NOT EXISTS `payments` (`id` char(36) not null, `game_id` char(36) not null, `stripe_session_id` text not null, `amount_cents` integer not null default '0', `status` text not null default 'pending', `created_at` datetime not null default CURRENT_TIMESTAMP, `updated_at` datetime not null default CURRENT_TIMESTAMP, foreign key(`game_id`) references `games`(`id`) on delete CASCADE, primary key (`id`))",
    "CREATE UNIQUE INDEX IF NOT EXISTS `payments_stripe_session_id_unique` on `payments` (`stripe_session_id`)",
    "CREATE INDEX IF NOT EXISTS `payments_game_id_index` on `payments` (`game_id`)",
    "CREATE INDEX IF NOT EXISTS `payments_stripe_session_id_index` on `payments` (`stripe_session_id`)",
];

/// The Knex migrations this schema stands for, recorded on a fresh database so the Node API's
/// migrator sees them as run and doesn't try to create the tables again.
const KNEX_MIGRATIONS: &[&str] = &[
    "20230925210435_create_games.js",
    "20240608152411_add_game_slug.js",
    "20240611065903_migrate_game_actions.js",
    "20240611072133_remove_game_actions.js",
    "20260503200000_add_organizer_email_to_games.js",
    "20260503210000_add_avatar_image_to_players.js",
    "20260708192116_add_premium_to_games.ts",
    "20260708192117_create_payments.ts",
];

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let built_by_knex = tx.schema().has_table("knex_migrations").await?;

    for statement in STATEMENTS {
        tx.query(*statement).statement().await?;
    }

    if !built_by_knex {
        record_knex_migrations(tx).await?;
    }

    Ok(())
}

async fn record_knex_migrations(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("CREATE TABLE `knex_migrations` (`id` integer not null primary key autoincrement, `name` varchar(255), `batch` integer, `migration_time` datetime)")
        .statement()
        .await?;
    tx.query("CREATE TABLE `knex_migrations_lock` (`index` integer not null primary key autoincrement, `is_locked` integer)")
        .statement()
        .await?;
    tx.query("INSERT INTO `knex_migrations_lock` (`is_locked`) VALUES (0)").statement().await?;

    // Knex stores `new Date()`, which SQLite keeps as epoch milliseconds...
    let now = laravel::now().timestamp().as_millisecond();
    for &name in KNEX_MIGRATIONS {
        laravel::db::query!(tx, "INSERT INTO `knex_migrations` (`name`, `batch`, `migration_time`) VALUES ({name}, 1, {now})")
            .insert()
            .await?;
    }

    Ok(())
}
