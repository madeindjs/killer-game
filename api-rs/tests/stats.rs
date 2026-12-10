mod support;

use app::models::Player;
use laravel::testing::prelude::*;
use support::{game, player, start};

#[laravel::test]
async fn stats_count_games_and_eliminations(app: Application) -> laravel::Result<()> {
    start(&game("started").await).await;
    let game = game("other").await;
    let alice = player(&game, "alice").await;
    Player::query()
        .filter(Player::id.eq(&alice.id))
        .update()
        .killed_at(Some(app::support::iso_now()))
        .await?;

    app.get("/stats")
        .await
        .assert_ok()
        .assert_json_path("data.counts.games_created", 2)
        .assert_json_path("data.counts.games_started", 1)
        .assert_json_path("data.counts.games_finished", 0)
        .assert_json_path("data.counts.players_eliminated", 1)
        .assert_json_path("data.counts.players_eliminated_last_6_months", 1)
        .assert_json_path("data.version", env!("CARGO_PKG_VERSION"));

    Ok(())
}
