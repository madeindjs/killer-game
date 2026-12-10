use std::collections::HashMap;
use std::sync::Mutex;

/// Which players have an open event stream, per game. A player may have several connections
/// (tabs, devices) and stays online until the last one closes. Lost on restart, which is fine:
/// clients reconnect and register again.
#[derive(Default)]
pub struct Presence {
    connections: Mutex<HashMap<String, HashMap<String, usize>>>,
}

impl Presence {
    /// Returns whether the player just came online.
    pub fn connect(&self, game_id: &str, player_id: &str) -> bool {
        let mut games = self.connections.lock().expect("presence lock");
        let count = games
            .entry(game_id.to_owned())
            .or_default()
            .entry(player_id.to_owned())
            .or_default();
        *count += 1;

        *count == 1
    }

    /// Returns whether the player just went offline.
    pub fn disconnect(&self, game_id: &str, player_id: &str) -> bool {
        let mut games = self.connections.lock().expect("presence lock");
        let Some(players) = games.get_mut(game_id) else {
            return false;
        };
        let Some(count) = players.get_mut(player_id) else {
            return false;
        };

        if *count > 1 {
            *count -= 1;
            return false;
        }

        players.remove(player_id);
        if players.is_empty() {
            games.remove(game_id);
        }

        true
    }

    pub fn connected_player_ids(&self, game_id: &str) -> Vec<String> {
        let games = self.connections.lock().expect("presence lock");

        games
            .get(game_id)
            .map(|players| players.keys().cloned().collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::Presence;

    #[test]
    fn a_player_comes_online_with_their_first_connection() {
        let presence = Presence::default();

        assert!(presence.connect("g", "p"));
        assert!(!presence.connect("g", "p"));
        assert_eq!(presence.connected_player_ids("g"), vec!["p".to_owned()]);
    }

    #[test]
    fn a_player_goes_offline_with_their_last_connection() {
        let presence = Presence::default();
        presence.connect("g", "p");
        presence.connect("g", "p");

        assert!(!presence.disconnect("g", "p"));
        assert!(presence.disconnect("g", "p"));
        assert!(presence.connected_player_ids("g").is_empty());
    }

    #[test]
    fn disconnecting_an_unknown_player_does_nothing() {
        let presence = Presence::default();

        assert!(!presence.disconnect("g", "p"));
    }
}
