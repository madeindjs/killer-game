use laravel::prelude::*;
use laravel::view::Html;
use utoipa::OpenApi;

use crate::http::handlers::{
    game_dashboards, game_events, game_payments, game_player_tables, game_players, games, player_avatars, player_kills,
    player_statuses, players, stats, stripe_webhooks,
};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Killer Game API",
        description = "API for managing Killer Game parties - Create games, manage players, and track eliminations"
    ),
    tags(
        (name = "Games", description = "Game management endpoints"),
        (name = "Players", description = "Player management endpoints"),
        (name = "Payments", description = "Premium upgrades through Stripe"),
        (name = "Stats", description = "Application statistics"),
    ),
    paths(
        games::store, games::show, games::update, games::destroy,
        game_dashboards::show, game_events::show,
        game_players::index, game_players::store, game_players::update, game_players::destroy,
        game_player_tables::show,
        game_payments::store, game_payments::show,
        players::show, player_statuses::show, player_kills::store, player_kills::store_next,
        player_avatars::show, player_avatars::store, player_avatars::destroy,
        stats::show, stripe_webhooks::store,
    )
)]
struct ApiDoc;

pub async fn json() -> Json<utoipa::openapi::OpenApi> {
    let mut document = ApiDoc::openapi();
    document.info.version = env!("CARGO_PKG_VERSION").to_owned();

    Json(document)
}

/// Swagger UI, loaded from a CDN and pointed at the OpenAPI document.
pub async fn show() -> Html {
    Html::raw(
        r##"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>Killer Game API</title>
  <link rel="stylesheet" href="https://unpkg.com/swagger-ui-dist@5/swagger-ui.css">
</head>
<body>
  <div id="swagger-ui"></div>
  <script src="https://unpkg.com/swagger-ui-dist@5/swagger-ui-bundle.js" crossorigin></script>
  <script>
    window.ui = SwaggerUIBundle({ url: "/docs/json", dom_id: "#swagger-ui", docExpansion: "full", deepLinking: false });
  </script>
</body>
</html>"##,
    )
}
