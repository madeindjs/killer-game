mod support;

use std::time::Duration;

use app::actions::games;
use app::services::game_feed::{self, FeedItem};
use futures::{Stream, StreamExt};
use laravel::testing::prelude::*;
use support::{game, player};

async fn next(stream: &mut (impl Stream<Item = FeedItem> + Unpin)) -> FeedItem {
    tokio::time::timeout(Duration::from_secs(2), stream.next())
        .await
        .expect("an event in time")
        .expect("an open stream")
}

async fn next_message(stream: &mut (impl Stream<Item = FeedItem> + Unpin)) -> serde_json::Value {
    loop {
        if let FeedItem::Message(message) = next(stream).await {
            return message;
        }
    }
}

#[laravel::test]
async fn an_unknown_game_has_no_stream(app: Application) {
    app.get("/games/unknown/sse").await.assert_status(404);
}

#[laravel::test]
async fn listeners_get_the_connected_players_right_away(_app: Application) -> laravel::Result<()> {
    let game = game("party").await;

    let mut organizer = Box::pin(game_feed::listen(&game.id, None).await?);

    assert!(matches!(next(&mut organizer).await, FeedItem::Connected));
    assert_eq!(
        next_message(&mut organizer).await,
        json!({ "event": "PlayerPresence", "payload": { "connected_player_ids": [] } })
    );

    Ok(())
}

#[laravel::test]
async fn listeners_get_the_games_events(_app: Application) -> laravel::Result<()> {
    let mut game = game("party").await;
    let mut organizer = Box::pin(game_feed::listen(&game.id, None).await?);
    next_message(&mut organizer).await;

    game.name = Some("updated".to_owned());
    games::save(&mut game).await?;

    let message = next_message(&mut organizer).await;
    assert_eq!(message["event"], "GameUpdated");
    assert_eq!(message["payload"]["name"], "updated");
    assert!(message["payload"].get("private_token").is_none());

    Ok(())
}

#[laravel::test]
async fn listeners_see_players_come_and_go(_app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    let alice = player(&game, "alice").await;
    let mut organizer = Box::pin(game_feed::listen(&game.id, None).await?);
    next_message(&mut organizer).await;

    let alice_stream = game_feed::listen(&game.id, Some(alice.id.clone())).await?;
    assert_eq!(
        next_message(&mut organizer).await["payload"],
        json!({ "connected_player_ids": [alice.id] })
    );

    drop(alice_stream);
    assert_eq!(
        next_message(&mut organizer).await["payload"],
        json!({ "connected_player_ids": [] })
    );

    Ok(())
}

#[laravel::test]
async fn only_a_players_own_token_marks_them_connected(_app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    let other = support::game("other").await;
    let alice = player(&game, "alice").await;

    assert_eq!(
        game_feed::authenticate(&game.id, Some(&alice.id), Some("wrong")).await?,
        None
    );
    assert_eq!(
        game_feed::authenticate(&other.id, Some(&alice.id), Some(&alice.private_token)).await?,
        None
    );
    assert_eq!(
        game_feed::authenticate(&game.id, Some(&alice.id), Some(&alice.private_token)).await?,
        Some(alice.id.clone())
    );

    Ok(())
}
