use laravel::model::model;
use serde::{Serialize, Serializer};
use serde_json::{Value, json};

#[model]
pub struct Player {
    pub id: String,
    pub name: String,
    pub private_token: String,
    #[serde(rename = "order")]
    #[column("order")]
    pub position: i64,
    pub killed_at: Option<String>,
    pub kill_token: i64,
    pub killed_by: Option<String>,
    pub game_id: String,
    /// The react-nice-avatar configuration, stored as JSON text like the Node API does...
    pub avatar: Option<String>,
    /// Left to the `CURRENT_TIMESTAMP` default and never touched again, like Knex did...
    #[default]
    #[column("created_at")]
    #[serde(rename = "created_at")]
    pub created: String,
    #[default]
    #[column("updated_at")]
    #[serde(rename = "updated_at")]
    pub updated: String,
    pub action: Option<String>,
    #[serde(serialize_with = "has_image")]
    pub avatar_image: Option<Vec<u8>>,
}

/// The player as other players may see them: no tokens, chain position, or target.
#[derive(Serialize)]
pub struct PublicPlayer<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub game_id: &'a str,
    pub avatar: &'a Option<String>,
    pub avatar_image: bool,
}

impl Player {
    pub fn is_own_token(&self, token: Option<&str>) -> bool {
        token == Some(self.private_token.as_str())
    }

    pub fn is_dead(&self) -> bool {
        self.killed_at.is_some()
    }

    pub fn sanitize(&self) -> PublicPlayer<'_> {
        PublicPlayer {
            id: &self.id,
            name: &self.name,
            game_id: &self.game_id,
            avatar: &self.avatar,
            avatar_image: self.avatar_image.is_some(),
        }
    }

    pub fn sanitized_json(&self) -> Value {
        json!(self.sanitize())
    }

    /// A placeholder for a player the viewer may not know yet, keeping only when they died.
    pub fn anonymized_json(&self) -> Value {
        json!({
            "id": format!("hidden-{}", uuid::Uuid::new_v4()),
            "name": "hidden",
            "action": "hidden",
            "kill_token": -1,
            "killed_at": self.killed_at,
            "killed_by": "hidden",
            "order": -1,
            "private_token": "hidden",
            "game_id": self.game_id,
            "avatar_image": false,
        })
    }
}

fn has_image<S: Serializer>(image: &Option<Vec<u8>>, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_bool(image.is_some())
}
