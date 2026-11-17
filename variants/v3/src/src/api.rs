//! Battlesnake API v1 request/response types (docs: reference/docs/docs/api).

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coord {
    pub x: i32,
    pub y: i32,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleSettings {
    #[serde(default)]
    pub shrink_every_n_turns: i32,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct RulesetSettings {
    #[serde(default)]
    pub food_spawn_chance: i32,
    #[serde(default)]
    pub minimum_food: i32,
    #[serde(default)]
    pub hazard_damage_per_turn: i32,
    #[serde(default)]
    pub royale: RoyaleSettings,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Ruleset {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub settings: RulesetSettings,
}

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
pub struct Game {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub ruleset: Ruleset,
    #[serde(default)]
    pub map: String,
    #[serde(default = "default_timeout")]
    pub timeout: u64,
    #[serde(default)]
    pub source: String,
}

fn default_timeout() -> u64 {
    500
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct ApiSnake {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub health: i32,
    pub body: Vec<Coord>,
    #[serde(default)]
    pub latency: serde_json::Value,
    pub head: Coord,
    #[serde(default)]
    pub length: i32,
    #[serde(default)]
    pub shout: String,
    #[serde(default)]
    pub squad: String,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct ApiBoard {
    pub height: i32,
    pub width: i32,
    #[serde(default)]
    pub food: Vec<Coord>,
    #[serde(default)]
    pub hazards: Vec<Coord>,
    pub snakes: Vec<ApiSnake>,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct GameState {
    pub game: Game,
    pub turn: i32,
    pub board: ApiBoard,
    pub you: ApiSnake,
}

#[derive(Serialize, Debug)]
pub struct MoveResponse {
    #[serde(rename = "move")]
    pub mv: &'static str,
    pub shout: String,
}

#[derive(Serialize, Debug)]
pub struct InfoResponse {
    pub apiversion: &'static str,
    pub author: &'static str,
    pub color: &'static str,
    pub head: &'static str,
    pub tail: &'static str,
    pub version: &'static str,
}
