//! The game preview (GAME-60 to GAME-65), in the one route table (AGENT-8): the open song played as
//! a game plays it. Open to agents (AGENT-11): none writes the song, so each answers a read-only
//! window too, and none waits for the session but a sound effect's first bake, which reads what
//! plays.

use std::sync::Arc;

use anyhow::bail;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::Value;

use crate::AppState;
use crate::routes::{ApiError, blocking};

type S = State<Arc<AppState>>;
type ApiResult = Result<Json<Value>, ApiError>;

crate::api::routes! {
    GET "/api/game" => game_get; reads, agents,
        "What the open song gives a game: its parts (from its markers), stinger tracks, sound effects with their takes, game values (as they play, and as the code says them), and the move waiting for its line",
        r#"{}"#;
    POST "/api/game/to" => game_to; reads, agents,
        "Move the song to a part on its next line, as a game's to() does: at is now, beat, bar (unless given) or end; playing, it lands there and loops the part; stopped, at once",
        r#"{"session": 7, "part": "fight", "at": "bar"}"#;
    POST "/api/game/stinger" => game_stinger; reads, agents,
        "Play one take of a stinger track over the song from the next beat (unless at says bar), drawn as a game draws it, never the one it played last; seed starts the draws again, as a game opened with it",
        r#"{"session": 7, "track": "win", "at": "beat", "seed": 7}"#;
    POST "/api/game/play" => game_play; reads, agents,
        "Play one take of a sound effect now, as a game's play() does: the take alone through the song's mixer, never the one it played last; seed as for a stinger",
        r#"{"session": 7, "sound": "coin"}"#;
    POST "/api/game/value" => game_value; reads, agents,
        "Set a game value as a game does, listening only: it plays at once and in every change after, and the song's code keeps its own; value null puts that back",
        r#"{"session": 7, "name": "danger", "value": 0.8}"#;
}

/// A seed, a whole number, as a page's `open` takes it (GAME-14): refused in its words.
fn seed_of(seed: Option<f64>) -> anyhow::Result<Option<i64>> {
    match seed {
        None => Ok(None),
        Some(s) if s.is_finite() && s.fract() == 0.0 && s.abs() < 9.0e15 => Ok(Some(s as i64)),
        Some(s) => bail!("seed takes a whole number, such as 1: not {s}."),
    }
}

async fn game_get(State(s): S) -> ApiResult {
    Ok(Json(blocking(move || s.graph.game()).await?))
}

#[derive(Deserialize)]
struct ToReq {
    #[serde(default)]
    session: Option<u64>,
    part: String,
    #[serde(default)]
    at: Option<String>,
}

async fn game_to(State(s): S, Json(r): Json<ToReq>) -> ApiResult {
    Ok(Json(blocking(move || s.graph.game_to(r.session, &r.part, r.at.as_deref())).await?))
}

#[derive(Deserialize)]
struct StingerReq {
    #[serde(default)]
    session: Option<u64>,
    track: String,
    #[serde(default)]
    at: Option<String>,
    #[serde(default)]
    seed: Option<f64>,
}

async fn game_stinger(State(s): S, Json(r): Json<StingerReq>) -> ApiResult {
    Ok(Json(blocking(move || s.graph.game_stinger(r.session, &r.track, r.at.as_deref(), seed_of(r.seed)?)).await?))
}

#[derive(Deserialize)]
struct PlayReq {
    #[serde(default)]
    session: Option<u64>,
    sound: String,
    #[serde(default)]
    seed: Option<f64>,
}

async fn game_play(State(s): S, Json(r): Json<PlayReq>) -> ApiResult {
    Ok(Json(blocking(move || s.graph.game_play(r.session, &r.sound, seed_of(r.seed)?)).await?))
}

#[derive(Deserialize)]
struct ValueReq {
    #[serde(default)]
    session: Option<u64>,
    name: String,
    /// Null: the song's own.
    value: Option<f64>,
}

async fn game_value(State(s): S, Json(r): Json<ValueReq>) -> ApiResult {
    Ok(Json(blocking(move || s.graph.game_value(r.session, &r.name, r.value)).await?))
}

#[cfg(test)]
#[path = "routes_game_tests.rs"]
mod tests;
