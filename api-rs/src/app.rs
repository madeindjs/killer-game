use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::{ConvertEmptyStringsToNull, TrimStrings, TrustHosts};
use laravel::prelude::*;
use serde_json::json;

use crate::routes;
use crate::services::events::EventBus;
use crate::services::ntfy;
use crate::services::presence::Presence;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_services(|app| {
            app.instance(EventBus::default());
            app.instance(Presence::default());
        })
        .with_routing(|routing, _| {
            routing.routes(routes::api::routes).health("/up");
        })
        .with_middleware(|middleware, _| {
            // A token-authenticated JSON API behind a proxy: keep input as sent, like the Node API...
            middleware.remove::<TrustHosts>();
            middleware.remove::<TrimStrings>();
            middleware.remove::<ConvertEmptyStringsToNull>();
        })
        .with_errors(|errors, _| {
            errors.report_all(|error| {
                let message = format!("⚠️ Error {error}");
                let _ = laravel::task::background(async move {
                    ntfy::notify(message).await;
                    Ok(())
                });
            });
            errors.respond(|response, error, _request| {
                if !response.status().is_server_error() {
                    return response;
                }

                (
                    response.status(),
                    Json(json!({ "error": error.to_string() })),
                )
                    .into_response()
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
