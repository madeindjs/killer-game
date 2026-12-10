use laravel::testing::prelude::*;

#[laravel::test]
async fn the_openapi_document_lists_every_route(app: Application) {
    let response = app.get("/docs/json").await;

    response
        .assert_ok()
        .assert_json_path("info.title", "Killer Game API")
        .assert_json_path("info.version", env!("CARGO_PKG_VERSION"));
    let paths = response.json()["paths"].as_object().unwrap().clone();
    for path in [
        "/games",
        "/games/{id}",
        "/games/{id}/dashboard",
        "/games/{id}/sse",
        "/games/{id}/players",
        "/games/{id}/players/table",
        "/games/{gameId}/players/{playerId}",
        "/games/{id}/payments/checkout",
        "/games/{id}/payments/latest",
        "/players/{id}",
        "/players/{id}/status",
        "/players/{id}/kill",
        "/players/{id}/kill-next",
        "/players/{playerId}/avatar-image",
        "/stats",
        "/stripe/webhook",
    ] {
        assert!(paths.contains_key(path), "missing {path}");
    }
}

#[laravel::test]
async fn swagger_ui_is_served(app: Application) {
    app.get("/docs")
        .await
        .assert_ok()
        .assert_see("swagger-ui")
        .assert_see("/docs/json");
}
