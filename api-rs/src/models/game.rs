use laravel::model::model;
use serde::Serialize;
use serde_json::{Value, json};

#[model]
pub struct Game {
    pub id: String,
    pub name: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub private_token: Option<String>,
    /// Left to the `CURRENT_TIMESTAMP` default and never touched again, like Knex did...
    #[default]
    #[column("created_at")]
    #[serde(rename = "created_at")]
    pub created: String,
    #[default]
    #[column("updated_at")]
    #[serde(rename = "updated_at")]
    pub updated: String,
    pub slug: Option<String>,
    pub organizer_email: Option<String>,
    #[default]
    pub premium: bool,
}

/// The game as anyone may see it: everything but the admin token.
#[derive(Serialize)]
pub struct PublicGame<'a> {
    pub id: &'a str,
    pub name: &'a Option<String>,
    pub slug: &'a Option<String>,
    pub started_at: &'a Option<String>,
    pub finished_at: &'a Option<String>,
    pub organizer_email: &'a Option<String>,
    pub premium: bool,
}

impl Game {
    pub async fn find_by_id_or_slug(id_or_slug: &str) -> laravel::Result<Option<Self>> {
        if let Some(game) = Self::find(id_or_slug.to_owned()).await? {
            return Ok(Some(game));
        }

        Self::first_where(Self::slug.eq(id_or_slug)).await
    }

    pub fn is_admin_token(&self, token: Option<&str>) -> bool {
        token.is_some() && self.private_token.as_deref() == token
    }

    pub fn sanitize(&self) -> PublicGame<'_> {
        PublicGame {
            id: &self.id,
            name: &self.name,
            slug: &self.slug,
            started_at: &self.started_at,
            finished_at: &self.finished_at,
            organizer_email: &self.organizer_email,
            premium: self.premium,
        }
    }

    pub fn sanitized_json(&self) -> Value {
        json!(self.sanitize())
    }

    pub fn display_name(&self) -> &str {
        self.name.as_deref().unwrap_or_default()
    }
}
