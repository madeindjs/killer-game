use std::future::Future;

use laravel::axum::http::request::Parts;
use laravel::context::Context;
use rmcp::handler::server::common::Extension;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{schemars, tool, tool_handler, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::actions::players::NewPlayer;
use crate::actions::{games, players};
use crate::models::{Game, Player};
use crate::support::iso_now;

const NOT_ENOUGH_PLAYERS: &str = "game can't be started because there are not enough players";

#[derive(Clone)]
pub struct KillerGameMcp {
    tool_router: ToolRouter<Self>,
}

impl Default for KillerGameMcp {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct CreateGame {
    /// Name of the game
    pub name: String,
    /// Email of the game organizer
    pub organizer_email: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct GetGame {
    /// Game ID or slug
    pub id_or_slug: String,
    /// Game private admin token. If provided and valid, the full game record is returned.
    pub private_token: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct UpdateGame {
    /// Game ID or slug
    pub id_or_slug: String,
    /// Game private admin token
    pub private_token: String,
    /// New game name
    pub name: Option<String>,
    /// ISO timestamp when the game starts
    pub started_at: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct GameAdmin {
    /// Game ID or slug
    pub id_or_slug: String,
    /// Game private admin token
    pub private_token: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct StartGame {
    /// Game ID or slug
    pub id_or_slug: String,
    /// Game private admin token
    pub private_token: String,
    /// Randomly reassign the whole chain of targets before starting (only when the game is not started yet)
    pub shuffle: Option<bool>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct GamePlayers {
    /// Game ID or slug
    pub game_id_or_slug: String,
    /// Game private admin token
    pub private_token: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct AddPlayer {
    /// Game ID or slug
    pub game_id_or_slug: String,
    /// Game private admin token
    pub private_token: String,
    /// Player name
    pub name: String,
    /// Elimination task assigned to this player
    pub action: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct UpdatePlayer {
    /// Player ID
    pub player_id: String,
    /// Game private admin token
    pub private_token: String,
    /// New player name
    pub name: Option<String>,
    /// New elimination task
    pub action: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub struct PlayerAdmin {
    /// Player ID
    pub player_id: String,
    /// Game private admin token
    pub private_token: String,
}

#[tool_router]
impl KillerGameMcp {
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Create a new Killer party game. Returns the full game record including the private admin token."
    )]
    async fn create_game(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<CreateGame>,
    ) -> CallToolResult {
        run(&parts, "failed to create game", async {
            non_empty(&input.name, "name")?;
            let game = games::create(&input.name, input.organizer_email.as_deref()).await?;
            Ok(json!(game))
        })
        .await
    }

    #[tool(
        description = "Get a game by ID or slug. Provide the game private_token for full details; otherwise only public fields are returned."
    )]
    async fn get_game(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<GetGame>,
    ) -> CallToolResult {
        run(&parts, "failed to get game", async {
            let game = Game::find_by_id_or_slug(&input.id_or_slug)
                .await?
                .ok_or(ToolError::Message("game not found"))?;
            if game.is_admin_token(input.private_token.as_deref()) {
                return Ok(json!(game));
            }
            Ok(game.sanitized_json())
        })
        .await
    }

    #[tool(
        description = "Rename a game or set its start timestamp. Requires the game private_token."
    )]
    async fn update_game(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<UpdateGame>,
    ) -> CallToolResult {
        run(&parts, "failed to update game", async {
            let mut game = game_admin(&input.id_or_slug, &input.private_token).await?;
            if input.started_at.is_some() && count_players(&game).await? < 2 {
                return Err(ToolError::Message(NOT_ENOUGH_PLAYERS));
            }

            if let Some(name) = input.name {
                game.name = Some(name);
            }
            if let Some(started_at) = input.started_at {
                game.started_at = Some(started_at);
            }
            games::save(&mut game).await?;

            Ok(json!(game))
        })
        .await
    }

    #[tool(
        description = "Delete a game and all its players. Requires the game private_token.",
        annotations(destructive_hint = true)
    )]
    async fn delete_game(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<GameAdmin>,
    ) -> CallToolResult {
        run(&parts, "failed to delete game", async {
            let game = game_admin(&input.id_or_slug, &input.private_token).await?;
            games::delete(game).await?;
            Ok(json!({ "success": true }))
        })
        .await
    }

    #[tool(
        description = "Start a game by setting its start timestamp to now. Requires the game private_token and at least 2 players. Targets are revealed to players only once the game is started."
    )]
    async fn start_game(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<StartGame>,
    ) -> CallToolResult {
        run(&parts, "failed to start game", async {
            let mut game = game_admin(&input.id_or_slug, &input.private_token).await?;
            if count_players(&game).await? < 2 {
                return Err(ToolError::Message(NOT_ENOUGH_PLAYERS));
            }

            if input.shuffle == Some(true) && game.started_at.is_none() {
                players::shuffle(&game.id).await?;
            }
            game.started_at = Some(iso_now());
            games::save(&mut game).await?;

            Ok(json!(game))
        })
        .await
    }

    #[tool(
        description = "List all players in a game. Requires the game private_token for full records."
    )]
    async fn list_players(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<GamePlayers>,
    ) -> CallToolResult {
        run(&parts, "failed to list players", async {
            let game = game_admin(&input.game_id_or_slug, &input.private_token).await?;
            let players = Player::query()
                .filter(Player::game_id.eq(&game.id))
                .order_by(Player::name)
                .get()
                .await?;
            Ok(json!({ "data": players }))
        })
        .await
    }

    #[tool(
        description = "Add a player to a game. Requires the game private_token. Returns the player record including the private token."
    )]
    async fn add_player(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<AddPlayer>,
    ) -> CallToolResult {
        run(&parts, "failed to add player", async {
            non_empty(&input.name, "name")?;
            let game = game_admin(&input.game_id_or_slug, &input.private_token).await?;
            let player = players::create(
                &game,
                NewPlayer {
                    name: &input.name,
                    action: input.action.as_deref().unwrap_or_default(),
                    avatar: None,
                },
            )
            .await?;
            Ok(json!(player))
        })
        .await
    }

    #[tool(description = "Update a player's name or action. Requires the game private_token.")]
    async fn update_player(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<UpdatePlayer>,
    ) -> CallToolResult {
        run(&parts, "failed to update player", async {
            let mut player = player_admin(&input.player_id, &input.private_token).await?;
            if let Some(name) = input.name {
                player.name = name;
            }
            if let Some(action) = input.action {
                player.action = Some(action);
            }
            let player = players::save(&player).await?;
            Ok(json!(player))
        })
        .await
    }

    #[tool(
        description = "Remove a player from a game. Requires the game private_token.",
        annotations(destructive_hint = true)
    )]
    async fn remove_player(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<PlayerAdmin>,
    ) -> CallToolResult {
        run(&parts, "failed to remove player", async {
            let player = player_admin(&input.player_id, &input.private_token).await?;
            players::delete(player).await?;
            Ok(json!({ "success": true }))
        })
        .await
    }
}

#[tool_handler(
    name = "killer-game",
    instructions = "Tools for managing Killer party games. Admin tools require the game private_token as an argument, exactly as returned when the game was created."
)]
impl rmcp::ServerHandler for KillerGameMcp {}

enum ToolError {
    Message(&'static str),
    Invalid(String),
    Failed(laravel::Error),
}

impl From<laravel::Error> for ToolError {
    fn from(error: laravel::Error) -> Self {
        Self::Failed(error)
    }
}

/// Run a tool inside the request's Laravel context, and answer with its JSON or its error.
async fn run(
    parts: &Parts,
    failure: &str,
    work: impl Future<Output = Result<Value, ToolError>>,
) -> CallToolResult {
    let Some(context) = parts.extensions.get::<Context>().cloned() else {
        return CallToolResult::error(vec![ContentBlock::text(failure)]);
    };

    match context.scope(work).await {
        Ok(value) => CallToolResult::success(vec![ContentBlock::text(value.to_string())]),
        Err(ToolError::Message(message)) => {
            CallToolResult::error(vec![ContentBlock::text(message)])
        }
        Err(ToolError::Invalid(message)) => {
            CallToolResult::error(vec![ContentBlock::text(message)])
        }
        Err(ToolError::Failed(error)) => {
            tracing::error!(%error, "MCP tool failed");
            CallToolResult::error(vec![ContentBlock::text(failure)])
        }
    }
}

async fn game_admin(id_or_slug: &str, token: &str) -> Result<Game, ToolError> {
    let game = Game::find_by_id_or_slug(id_or_slug)
        .await?
        .ok_or(ToolError::Message("game not found"))?;
    if !game.is_admin_token(Some(token)) {
        return Err(ToolError::Message("invalid game admin token"));
    }

    Ok(game)
}

async fn player_admin(player_id: &str, token: &str) -> Result<Player, ToolError> {
    let player = Player::find(player_id.to_owned())
        .await?
        .ok_or(ToolError::Message("player not found"))?;
    game_admin(&player.game_id, token).await?;

    Ok(player)
}

async fn count_players(game: &Game) -> Result<u64, ToolError> {
    Ok(Player::query()
        .filter(Player::game_id.eq(&game.id))
        .count()
        .await? as u64)
}

fn non_empty(value: &str, field: &str) -> Result<(), ToolError> {
    if value.is_empty() {
        return Err(ToolError::Invalid(format!("{field} must not be empty")));
    }
    Ok(())
}
