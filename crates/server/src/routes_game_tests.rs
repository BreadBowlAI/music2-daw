//! The game preview's routes (GAME-65) through a running server: in the one table, open to agents
//! (the tools key), writing nothing, each answering as its `Graph` call does, refusals in a page's
//! words.

use std::path::Path;

use serde_json::{Value, json};

use crate::graph::Graph;
use crate::routes_8b::tests::{get, post};
use crate::{ServeOptions, start_with};

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type().unwrap().is_dir() { copy(&src, &dst) } else { std::fs::copy(&src, &dst).map(drop).unwrap() }
    }
}

// GAME-65: GET /api/game and the four acts, with the tools key, on a copy of the `parts` fixture.
#[test]
fn the_game_routes_are_open_to_agents_and_answer_in_words() {
    let dir = std::env::temp_dir().join(format!("m2-routes-game-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/session/tests/fixtures/parts"), &dir);
    let running = start_with(
        ServeOptions { port: 0, web_dir: dir.join("no-web"), token: "t00ls".into(), page_token: "t0k".into() },
        Graph::silent().stored(),
    )
    .unwrap();
    let session = running.state.graph.open(&dir).unwrap()["session"].as_u64().unwrap();
    let url = &running.url;
    let tools = Some("t00ls");

    // In the table: open to agents, no write.
    for (method, path) in [
        ("GET", "/api/game"),
        ("POST", "/api/game/to"),
        ("POST", "/api/game/stinger"),
        ("POST", "/api/game/play"),
        ("POST", "/api/game/value"),
    ] {
        let r = crate::api::find(method, path).unwrap_or_else(|| panic!("{method} {path} is in the table"));
        assert!(r.agents && !r.writes, "{method} {path}: open to agents, and no write");
    }

    let game = get(url, "/api/game", "t00ls");
    let names: Vec<&str> = game["music"]["parts"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["explore", "fight", "boss"]);
    assert_eq!(
        game["music"]["stingers"],
        json!([{"track": "lose", "label": "Lose", "takes": 3}, {"track": "win", "label": "Win", "takes": 1}])
    );
    let sounds: Vec<&str> = game["sounds"].as_array().unwrap().iter().map(|s| s["track"].as_str().unwrap()).collect();
    assert_eq!(sounds, ["beat", "pad"], "the song's other tracks are sound effects to a game");
    assert_eq!((&game["values"], &game["waiting"]), (&json!([]), &Value::Null));

    let (status, moved) = post(url, "/api/game/to", tools, &json!({"session": session, "part": "fight"}));
    assert_eq!(
        (status, &moved),
        (200, &json!({"part": "fight", "at": "bar", "start": 8.0, "end": 16.0, "waiting": null})),
        "stopped: at once"
    );
    let (status, played) = post(url, "/api/game/stinger", tools, &json!({"session": session, "track": "lose", "at": "bar", "seed": 7}));
    assert_eq!((status, played["track"].as_str(), played["takes"].as_u64()), (200, Some("lose"), Some(3)), "{played:#}");
    let (status, played) = post(url, "/api/game/play", tools, &json!({"sound": "beat"}));
    assert_eq!((status, played["sound"].as_str(), played["take"].as_u64()), (200, Some("beat"), Some(1)), "{played:#}");

    let refused = |path: &str, body: Value| {
        let (status, answer) = post(url, path, tools, &body);
        assert_eq!(status, 400, "{path} {body}: {answer:#}");
        answer["error"].as_str().unwrap().to_string()
    };
    assert_eq!(
        refused("/api/game/to", json!({"part": "figth"})),
        "Name one of the song's parts: explore, fight or boss. It has no part figth."
    );
    assert_eq!(
        refused("/api/game/to", json!({"part": "fight", "at": "bars"})),
        "at is \"now\", \"beat\", \"bar\" or \"end\", not \"bars\"."
    );
    assert_eq!(
        refused("/api/game/stinger", json!({"track": "drums"})),
        "Name one of the song's stinger tracks: lose or win. It has no stinger track drums."
    );
    assert_eq!(
        refused("/api/game/play", json!({"sound": "win"})),
        "win is a stinger track: play it as a stinger, with POST /api/game/stinger."
    );
    assert_eq!(
        refused("/api/game/value", json!({"name": "danger", "value": 1})),
        "This song has no game value: declare one in its code, value(\"danger\", 0)."
    );
    assert_eq!(
        refused("/api/game/to", json!({"session": session + 1, "part": "fight"})),
        "the open project changed; refresh the graph before editing"
    );
    assert!(refused("/api/game/stinger", json!({"track": "win", "seed": 1.5})).contains("seed takes a whole number"));
    let _ = std::fs::remove_dir_all(&dir);
}
