//! The `/mcp` endpoint: a Model Context Protocol server so AI agents can run games.

mod tools;

use std::sync::{Arc, LazyLock};

use laravel::axum::extract::Request;
use laravel::axum::response::{IntoResponse, Response};
use laravel::context::Context;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use tower::ServiceExt;

pub use tools::KillerGameMcp;

static SERVICE: LazyLock<StreamableHttpService<KillerGameMcp, LocalSessionManager>> =
    LazyLock::new(|| {
        StreamableHttpService::new(
            || Ok(KillerGameMcp::new()),
            Arc::new(LocalSessionManager::default()),
            // The API sits behind a proxy on its own domain, and clients authenticate per tool...
            StreamableHttpServerConfig::default().disable_allowed_hosts(),
        )
    });

/// Hand the request to the MCP transport. Its sessions run tools on their own tasks, so the
/// request's Laravel context travels along for the tools to reach the database.
pub async fn handle(mut request: Request) -> Response {
    if let Some(context) = Context::current() {
        request.extensions_mut().insert(context);
    }

    match SERVICE.clone().oneshot(request).await {
        Ok(response) => response.into_response(),
        Err(infallible) => match infallible {},
    }
}
