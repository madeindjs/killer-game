mod support;

use app::models::Player;
use laravel::http::client::Attachment;
use laravel::testing::prelude::*;
use support::{game, player, reload, token};

#[laravel::test]
async fn uploading_to_an_unknown_player_is_not_found(app: Application) {
    app.post("/players/nope/avatar-image")
        .attach("image", Attachment::fake_image("me.png", 640, 480))
        .await
        .assert_status(404)
        .assert_json(json!({ "error": "Player not found" }));
}

#[laravel::test]
async fn uploading_needs_a_valid_token(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "alice").await;
    let url = format!("/players/{}/avatar-image", alice.id);

    app.post(&url)
        .attach("image", Attachment::fake_image("me.png", 640, 480))
        .await
        .assert_status(403);
    app.post(&url)
        .header("authorization", "bad")
        .attach("image", Attachment::fake_image("me.png", 640, 480))
        .await
        .assert_status(403)
        .assert_json(json!({ "error": "Invalid token" }));
}

#[laravel::test]
async fn a_player_uploads_their_avatar(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "alice").await;

    app.post(&format!("/players/{}/avatar-image", alice.id))
        .header("authorization", &alice.private_token)
        .attach("image", Attachment::fake_image("me.png", 640, 480))
        .await
        .assert_ok()
        .assert_json_path("data.avatar_image", true);

    let image = reload(&alice).await.avatar_image.expect("stored avatar");
    let decoded = image::load_from_memory_with_format(&image, image::ImageFormat::WebP).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (300, 300));
}

#[laravel::test]
async fn the_organizer_uploads_an_avatar(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "alice").await;

    app.post(&format!("/players/{}/avatar-image", alice.id))
        .header("authorization", token(&game))
        .attach("image", Attachment::fake_image("me.png", 64, 64))
        .await
        .assert_ok();
}

#[laravel::test]
async fn only_images_are_accepted(app: Application) {
    let game = game("party").await;
    let alice = player(&game, "alice").await;

    app.post(&format!("/players/{}/avatar-image", alice.id))
        .header("authorization", &alice.private_token)
        .attach("image", Attachment::fake("report.pdf", 6_000))
        .await
        .assert_status(400);
}

#[laravel::test]
async fn an_avatar_is_served_as_webp(app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    let alice = player(&game, "alice").await;
    let url = format!("/players/{}/avatar-image", alice.id);

    app.get(&url).await.assert_status(404);

    Player::query()
        .filter(Player::id.eq(&alice.id))
        .update()
        .avatar_image(Some(b"webp-bytes".to_vec()))
        .await?;

    app.get(&url)
        .await
        .assert_ok()
        .assert_header("content-type", "image/webp")
        .assert_header("cache-control", "public, max-age=86400")
        .assert_see("webp-bytes");

    Ok(())
}

#[laravel::test]
async fn a_player_deletes_their_avatar(app: Application) -> laravel::Result<()> {
    let game = game("party").await;
    let alice = player(&game, "alice").await;
    Player::query()
        .filter(Player::id.eq(&alice.id))
        .update()
        .avatar_image(Some(b"webp-bytes".to_vec()))
        .await?;
    let url = format!("/players/{}/avatar-image", alice.id);

    app.delete(&url)
        .header("authorization", "bad")
        .await
        .assert_status(403);
    app.delete(&url)
        .header("authorization", &alice.private_token)
        .await
        .assert_ok()
        .assert_json_path("data.avatar_image", false);

    assert!(reload(&alice).await.avatar_image.is_none());

    Ok(())
}
