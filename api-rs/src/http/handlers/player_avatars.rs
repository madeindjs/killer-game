use laravel::http::{Request, UploadedFile};
use laravel::prelude::*;

use crate::actions::players;
use crate::models::{Game, Player};
use crate::services::avatar;
use crate::support::{AuthToken, Rejection, Reply, error, success};

#[laravel::input]
#[validate(anyone)]
pub struct AvatarUpload {
    image: Option<UploadedFile>,
}

pub async fn show(Params(id): Params<String>) -> Reply {
    let image = Player::find(id)
        .await?
        .and_then(|player| player.avatar_image)
        .ok_or_else(|| error(404, "Player or avatar image not found"))?;

    Ok((
        [
            ("content-type", "image/webp"),
            ("cache-control", "public, max-age=86400"),
        ],
        image,
    )
        .into_response())
}

/// Replace the player's picture with the upload, cropped to a 300x300 WebP.
pub async fn store(Params(id): Params<String>, token: AuthToken, request: Request) -> Reply {
    let mut player = authorize(&id, &token).await?;

    let upload: AvatarUpload = request.validate().await.map_err(laravel::Error::from)?;
    let image = upload
        .image
        .ok_or_else(|| error(400, "No image file provided"))?;
    let content_type = image
        .content_type()
        .or(image.client_content_type())
        .unwrap_or_default();
    if !content_type.starts_with("image/") {
        return Err(error(400, "File must be an image"));
    }

    let bytes = image.bytes().await.map_err(laravel::Error::from)?;
    let webp = laravel::task::spawn_blocking(move || avatar::to_webp(&bytes))
        .await
        .map_err(laravel::Error::from)?
        .map_err(|_| error(400, "Failed to process image"))?;

    player.avatar_image = Some(webp);
    let player = players::write(&player).await?;

    success(player.sanitize())
}

pub async fn destroy(Params(id): Params<String>, token: AuthToken) -> Reply {
    let mut player = authorize(&id, &token).await?;

    player.avatar_image = None;
    let player = players::write(&player).await?;

    success(player.sanitize())
}

/// The player themselves or their game's organizer may change the picture.
async fn authorize(id: &str, token: &AuthToken) -> Result<Player, Rejection> {
    let player = Player::find(id.to_owned())
        .await?
        .ok_or_else(|| error(404, "Player not found"))?;
    let game = Game::find(player.game_id.clone())
        .await?
        .ok_or_else(|| error(404, "Game not found"))?;

    if !player.is_own_token(token.as_deref()) && !game.is_admin_token(token.as_deref()) {
        return Err(error(403, "Invalid token"));
    }

    Ok(player)
}
