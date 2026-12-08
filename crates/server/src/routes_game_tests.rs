//! The game preview's routes (GAME-65) through a running server: in the one table, writing
//! nothing; what there is to play open to agents (the tools key), the acts the musician's (AGENT-11);
//! each answering as its `Graph` call does, refusals in a page's words.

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

// GAME-65: GET /api/game with the tools key, and the four acts refused it and played with the
// page's key, on a copy of the `parts` fixture.
#[test]
fn the_game_routes_answer_the_musician_and_agents_read_them() {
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
    let (tools, page) = (Some("t00ls"), Some("t0k"));

    // In the table, none a write: what there is to play for agents, the acts the musician's.
    for (method, path, agents) in [
        ("GET", "/api/game", true),
        ("POST", "/api/game/to", false),
        ("POST", "/api/game/stinger", false),
        ("POST", "/api/game/play", false),
        ("POST", "/api/game/value", false),
    ] {
        let r = crate::api::find(method, path).unwrap_or_else(|| panic!("{method} {path} is in the table"));
        assert_eq!((r.agents, r.writes), (agents, false), "{method} {path}");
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

    // The tools key: each act refused in AGENT-11's words, and nothing moves.
    for (path, body) in [
        ("/api/game/to", json!({"session": session, "part": "fight"})),
        ("/api/game/stinger", json!({"session": session, "track": "win"})),
        ("/api/game/play", json!({"session": session, "sound": "beat"})),
        ("/api/game/value", json!({"session": session, "name": "danger", "value": 1})),
    ] {
        let (status, answer) = post(url, path, tools, &body);
        let words = crate::api::find("POST", path).unwrap().refusal();
        assert_eq!((status, answer["error"].as_str()), (403, Some(words.as_str())), "{path}");
    }
    assert_eq!(running.state.graph.status().looping, None, "no move was made");

    // The page's key: the musician's acts.
    let (status, moved) = post(url, "/api/game/to", page, &json!({"session": session, "part": "fight"}));
    assert_eq!(
        (status, &moved),
        (200, &json!({"part": "fight", "at": "bar", "start": 8.0, "end": 16.0, "waiting": null})),
        "stopped: at once"
    );
    let (status, played) = post(url, "/api/game/stinger", page, &json!({"session": session, "track": "lose", "at": "bar", "seed": 7}));
    assert_eq!((status, played["track"].as_str(), played["takes"].as_u64()), (200, Some("lose"), Some(3)), "{played:#}");
    let (status, played) = post(url, "/api/game/play", page, &json!({"sound": "beat"}));
    assert_eq!((status, played["sound"].as_str(), played["take"].as_u64()), (200, Some("beat"), Some(1)), "{played:#}");

    let refused = |path: &str, body: Value| {
        let (status, answer) = post(url, path, page, &body);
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
