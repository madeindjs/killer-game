use std::cmp::Reverse;

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{Game, Player};
use crate::support::{AuthToken, Reply, success, text};

/// The podium and the kill feed. Viewers only see the players they already know about: everyone
/// once the game is over, everyone for the organizer, and otherwise themselves and their victims.
#[utoipa::path(get, path = "/games/{id}/dashboard", tag = "Games", summary = "Game Dashboard", description = "Podium and kill feed. Players the viewer does not know yet are anonymized.", params(("id" = String, Path, description = "Game ID or slug")), responses((status = 200, description = "`{ data: GameDashboard }`")))]
pub async fn show(Params(id): Params<String>, token: AuthToken) -> Reply {
    let token = token.required()?;

    let game = Game::find_by_id_or_slug(&id)
        .await?
        .ok_or_else(|| text(404, "game not found"))?;
    let viewer = Player::first_where(Player::private_token.eq(token)).await?;
    let visibility = Visibility {
        everyone: game.finished_at.is_some() || game.is_admin_token(Some(token)),
        viewer_id: viewer.map(|viewer| viewer.id),
    };

    let players = Player::query().filter(Player::game_id.eq(&game.id)).get().await?;

    let mut podium: Vec<(&Player, Vec<&Player>)> = players
        .iter()
        .map(|player| (player, victims_of(&players, player)))
        .collect();
    podium.sort_by_key(|(player, kills)| (Reverse(kills.len()), player.is_dead()));
    let podium: Vec<Value> = podium
        .into_iter()
        .map(|(player, kills)| {
            json!({
                "player": visibility.show(player),
                "kills": kills.into_iter().map(|victim| visibility.show(victim)).collect::<Vec<_>>(),
            })
        })
        .collect();

    let mut victims: Vec<&Player> = players.iter().filter(|player| player.killed_by.is_some()).collect();
    victims.sort_by(|a, b| b.killed_at.cmp(&a.killed_at));
    let events: Vec<Value> = victims
        .into_iter()
        .map(|target| {
            let killer = players
                .iter()
                .find(|player| Some(&player.id) == target.killed_by.as_ref());
            json!({
                "action": target.action,
                "target": visibility.show(target),
                "player": killer.map_or(Value::Null, |killer| visibility.show(killer)),
                "at": target.killed_at,
            })
        })
        .collect();

    success(json!({ "podium": podium, "events": events }))
}

struct Visibility {
    everyone: bool,
    viewer_id: Option<String>,
}

impl Visibility {
    fn show(&self, player: &Player) -> Value {
        let known = self.everyone
            || self
                .viewer_id
                .as_ref()
                .is_some_and(|viewer| *viewer == player.id || player.killed_by.as_ref() == Some(viewer));

        if known { json!(player) } else { player.anonymized_json() }
    }
}

fn victims_of<'a>(players: &'a [Player], killer: &Player) -> Vec<&'a Player> {
    players
        .iter()
        .filter(|player| player.killed_by.as_ref() == Some(&killer.id))
        .collect()
}
