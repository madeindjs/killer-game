mod support;

use app::models::Player;
use laravel::testing::prelude::*;
use serde_json::Value;
use support::{game, player, token};

const ACCEPT: &str = "application/json, text/event-stream";

/// The JSON-RPC message in an SSE response body.
fn message(body: &str) -> Value {
    let data = body
        .lines()
        .filter_map(|line| line.strip_prefix("data: "))
        .find(|data| data.starts_with('{'))
        .expect("a JSON-RPC message");

    serde_json::from_str(data).unwrap()
}

async fn initialize(app: &Application) -> String {
    let response = app
        .post("/mcp")
        .json(json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "test", "version": "1.0.0" } },
        }))
        .header("accept", ACCEPT)
        .await;
    response.assert_ok();
    assert_eq!(
        message(&response.text())["result"]["serverInfo"]["name"],
        "killer-game"
    );
    let session = response
        .header("mcp-session-id")
        .expect("a session id")
        .to_owned();

    app.post("/mcp")
        .header("mcp-session-id", &session)
        .json(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .header("accept", ACCEPT)
        .await;

    session
}

async fn call(app: &Application, tool: &str, arguments: Value) -> Value {
    let session = initialize(app).await;
    let response = app
        .post("/mcp")
        .header("mcp-session-id", &session)
        .json(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": tool, "arguments": arguments } }))
        .header("accept", ACCEPT)
        .await;
    response.assert_ok();

    message(&response.text())["result"].clone()
}

fn content(result: &Value) -> Value {
    let text = result["content"][0]["text"].as_str().expect("text content");
    serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_owned()))
}

#[laravel::test]
async fn it_lists_the_tools(app: Application) {
    let session = initialize(&app).await;

    let response = app
        .post("/mcp")
        .header("mcp-session-id", &session)
        .json(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
        .header("accept", ACCEPT)
        .await;

    let mut names: Vec<String> = message(&response.text())["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "add_player",
            "create_game",
            "delete_game",
            "get_game",
            "list_players",
            "remove_player",
            "start_game",
            "update_game",
            "update_player",
        ]
    );
}

#[laravel::test]
async fn an_unknown_session_is_rejected(app: Application) {
    let response = app
        .post("/mcp")
        .header("mcp-session-id", "nope")
        .json(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
        .header("accept", ACCEPT)
        .await;

    assert_eq!(response.status(), 404);
}

#[laravel::test]
async fn it_creates_a_game(app: Application) {
    let result = call(
        &app,
        "create_game",
        json!({ "name": "MCP Test Game", "organizer_email": "test@example.com" }),
    )
    .await;

    let game = content(&result);
    assert_eq!(game["name"], "MCP Test Game");
    assert!(game["private_token"].is_string());
}

#[laravel::test]
async fn it_shows_the_token_only_to_the_admin(app: Application) {
    let game = game("party").await;

    let public = content(&call(&app, "get_game", json!({ "id_or_slug": game.id })).await);
    assert!(public.get("private_token").is_none());

    let admin = content(
        &call(
            &app,
            "get_game",
            json!({ "id_or_slug": game.id, "private_token": token(&game) }),
        )
        .await,
    );
    assert_eq!(admin["private_token"], token(&game));
}

#[laravel::test]
async fn it_adds_a_player_for_the_admin(app: Application) {
    let game = game("party").await;

    let added = call(
        &app,
        "add_player",
        json!({ "game_id_or_slug": game.id, "private_token": token(&game), "name": "Alice", "action": "Make them wink" }),
    )
    .await;
    let player = content(&added);
    assert_eq!(player["name"], "Alice");
    assert_eq!(player["game_id"], game.id);

    let refused = call(
        &app,
        "add_player",
        json!({ "game_id_or_slug": game.id, "private_token": "bad", "name": "Mallory" }),
    )
    .await;
    assert_eq!(refused["isError"], true);
    assert_eq!(content(&refused), "invalid game admin token");
}

#[laravel::test]
async fn a_game_needs_two_players_to_start(app: Application) {
    let game = game("party").await;

    let result = call(
        &app,
        "start_game",
        json!({ "id_or_slug": game.id, "private_token": token(&game) }),
    )
    .await;

    assert_eq!(result["isError"], true);
    assert!(
        content(&result)
            .as_str()
            .unwrap()
            .contains("not enough players")
    );
}

#[laravel::test]
async fn it_starts_and_shuffles_a_game(app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    for name in ["A", "B", "C"] {
        player(&game, name).await;
    }

    let result = call(
        &app,
        "start_game",
        json!({ "id_or_slug": game.id, "private_token": token(&game), "shuffle": true }),
    )
    .await;

    assert!(content(&result)["started_at"].is_string());
    let orders = Player::query()
        .filter(Player::game_id.eq(&game.id))
        .order_by(Player::position)
        .pluck(Player::position)
        .await?;
    assert_eq!(orders, vec![0, 1, 2]);

    Ok(())
}

#[laravel::test]
async fn it_updates_and_removes_players(app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    let alice = player(&game, "alice").await;

    let updated = call(
        &app,
        "update_player",
        json!({ "player_id": alice.id, "private_token": token(&game), "name": "Alicia" }),
    )
    .await;
    assert_eq!(content(&updated)["name"], "Alicia");

    let listed = call(
        &app,
        "list_players",
        json!({ "game_id_or_slug": game.id, "private_token": token(&game) }),
    )
    .await;
    assert_eq!(content(&listed)["data"][0]["name"], "Alicia");

    let removed = call(
        &app,
        "remove_player",
        json!({ "player_id": alice.id, "private_token": token(&game) }),
    )
    .await;
    assert_eq!(content(&removed), json!({ "success": true }));
    assert!(Player::find(alice.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn it_deletes_a_game(app: Application) -> laravel::Result<()> {
    let game = game("party").await;

    let result = call(
        &app,
        "delete_game",
        json!({ "id_or_slug": game.id, "private_token": token(&game) }),
    )
    .await;

    assert_eq!(content(&result), json!({ "success": true }));
    assert!(app::models::Game::find(game.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn invalid_input_is_an_error(app: Application) {
    let session = initialize(&app).await;

    let response = app
        .post("/mcp")
        .header("mcp-session-id", &session)
        .json(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "create_game", "arguments": { "name": 42 } } }))
        .header("accept", ACCEPT)
        .await;

    let reply = message(&response.text());
    assert!(
        reply.get("error").is_some() || reply["result"]["isError"] == true,
        "{reply}"
    );
}
