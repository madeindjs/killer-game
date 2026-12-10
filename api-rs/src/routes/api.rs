use laravel::http::Method;
use laravel::prelude::*;

use crate::http::handlers::{
    docs, game_dashboards, game_events, game_payments, game_player_tables, game_players, games, player_avatars,
    player_kills, player_statuses, players, stats, stripe_webhooks,
};

pub fn routes(route: &mut Router) {
    route.post("/games", games::store);
    route.get("/games/{id}", games::show);
    route.put("/games/{id}", games::update);
    route.delete("/games/{id}", games::destroy);

    route.get("/games/{id}/dashboard", game_dashboards::show);
    route.get("/games/{id}/sse", game_events::show);

    route.get("/games/{id}/players", game_players::index);
    route.post("/games/{id}/players", game_players::store);
    route.get("/games/{id}/players/table", game_player_tables::show);
    route.put("/games/{game_id}/players/{player_id}", game_players::update);
    route.delete("/games/{game_id}/players/{player_id}", game_players::destroy);

    route.get("/players/{id}", players::show);
    route.get("/players/{id}/status", player_statuses::show);
    route.post("/players/{id}/kill", player_kills::store);
    route.post("/players/{id}/kill-next", player_kills::store_next);
    route.get("/players/{id}/avatar-image", player_avatars::show);
    route.post("/players/{id}/avatar-image", player_avatars::store);
    route.delete("/players/{id}/avatar-image", player_avatars::destroy);

    route.post("/games/{id}/payments/checkout", game_payments::store);
    route.get("/games/{id}/payments/latest", game_payments::show);
    route.post("/stripe/webhook", stripe_webhooks::store);

    route.get("/stats", stats::show);

    route.get("/docs", docs::show);
    route.get("/docs/json", docs::json);

    route.on(&[Method::GET, Method::POST, Method::DELETE], "/mcp", crate::mcp::handle);
}
