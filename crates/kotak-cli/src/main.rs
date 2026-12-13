//! Agent-first CLI: every command prints JSON (except --help) so an AI
//! agent can drive the studio without a GUI. Exit 0 = ok, 1 = problem.

use kotak_core::{simulate_bot_seeded, Entity, World};
use std::process::exit;

fn load(path: &str) -> World {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| { println!("{}", serde_json::json!({"ok":false,"error":format!("read {path}: {e}")})); exit(1) });
    World::from_json(&text)
        .unwrap_or_else(|e| { println!("{}", serde_json::json!({"ok":false,"error":format!("parse {path}: {e}")})); exit(1) })
}

fn save(path: &str, w: &World) {
    // Round-trip guard (Dot P2): never write a world that cannot be read
    // back (e.g. a non-finite f32 serializing as JSON null). On failure
    // the file on disk is left untouched.
    let text = w.to_json();
    if let Err(e) = World::from_json(&text) {
        fail(format!("refusing to save unreadable world: {e}"));
    }
    std::fs::write(path, text + "\n")
        .unwrap_or_else(|e| { println!("{}", serde_json::json!({"ok":false,"error":e.to_string()})); exit(1) });
}
fn fail(e: String) -> ! {
    println!("{}", serde_json::json!({"ok":false,"error":e})); exit(1)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("help");
    match cmd {
        "validate" => {
            let w = load(args.get(1).map(|s| s.as_str()).unwrap_or("world.json"));
            let problems = w.validate();
            println!("{}", serde_json::json!({"ok": problems.is_empty(), "world": w.name, "problems": problems}));
            if !problems.is_empty() { exit(1) }
        }
        "list" => {
            let w = load(args.get(1).map(|s| s.as_str()).unwrap_or("world.json"));
            let entities: Vec<_> = w.entities.iter().map(|e| serde_json::json!({
                "id": e.id, "kind": e.kind, "name": e.name, "pos": e.pos, "collidable": e.collidable
            })).collect();
            println!("{}", serde_json::json!({"ok":true,"world":w.name,"spawn":w.spawn,
                "rabbit":w.rabbit.name,"minigame":w.minigame.kind,"target":w.minigame.target,
                "berries":w.berries.len(),"entities":entities}));
        }
        "simulate" => {
            let w = load(args.get(1).map(|s| s.as_str()).unwrap_or("world.json"));
            let max: f32 = args.windows(2).find(|p| p[0] == "--max-seconds")
                .and_then(|p| p[1].parse().ok()).unwrap_or(180.0);
            let seed: u32 = args.windows(2).find(|p| p[0] == "--seed")
                .and_then(|p| p[1].parse().ok()).unwrap_or(1);
            let r = simulate_bot_seeded(&w, max, seed);
            println!("{}", serde_json::json!({"ok": r.won, "report": r}));
            if !r.won { exit(1) }
        }
        "set-prop" => {
            // kotak set-prop <world.json> <path> <json-value>
            // e.g. set-prop world.json minigame.target 15
            //      set-prop world.json entity:well.color '"#123456"'
            let (Some(path), Some(prop), Some(raw)) = (args.get(1), args.get(2), args.get(3))
                else { fail("usage: kotak set-prop <world.json> <path> <json-value>".into()) };
            let value: serde_json::Value = serde_json::from_str(raw)
                .unwrap_or_else(|e| fail(format!("value is not valid JSON: {e}")));
            let mut w = load(path);
            if let Err(e) = w.set_prop(prop, &value) { fail(e) }
            let problems = w.validate();
            if !problems.is_empty() { fail(format!("edit would make world invalid: {}", problems.join("; "))) }
            save(path, &w);
            println!("{}", serde_json::json!({"ok":true,"path":path,"prop":prop,"value":value}));
        }
        "add-entity" => {
            // kotak add-entity <world.json> '<entity-json>'
            let (Some(path), Some(raw)) = (args.get(1), args.get(2))
                else { fail("usage: kotak add-entity <world.json> '<entity-json>'".into()) };
            let e: Entity = serde_json::from_str(raw)
                .unwrap_or_else(|e| fail(format!("entity is not valid: {e}")));
            let id = e.id.clone();
            let mut w = load(path);
            if let Err(e) = w.add_entity(e) { fail(e) }
            let problems = w.validate();
            if !problems.is_empty() { fail(format!("edit would make world invalid: {}", problems.join("; "))) }
            save(path, &w);
            println!("{}", serde_json::json!({"ok":true,"path":path,"added":id,"entities":w.entities.len()}));
        }
        "remove-entity" => {
            let (Some(path), Some(id)) = (args.get(1), args.get(2))
                else { fail("usage: kotak remove-entity <world.json> <entity-id>".into()) };
            let mut w = load(path);
            if let Err(e) = w.remove_entity(id) { fail(e) }
            save(path, &w);
            println!("{}", serde_json::json!({"ok":true,"path":path,"removed":id,"entities":w.entities.len()}));
        }
        "set-target" => { // legacy alias for set-prop minigame.target
            let path = args.get(1).map(|s| s.as_str()).unwrap_or("world.json");
            let n: u32 = args.get(2).and_then(|s| s.parse().ok())
                .unwrap_or_else(|| { println!("{}", serde_json::json!({"ok":false,"error":"usage: kotak set-target <world.json> <n>"})); exit(1) });
            let mut w = load(path);
            if let Err(e) = w.set_target(n) {
                println!("{}", serde_json::json!({"ok":false,"error":e})); exit(1);
            }
            save(path, &w);
            println!("{}", serde_json::json!({"ok":true,"target":n,"path":path}));
        }
        _ => {
            println!("kotak — agent-first CLI for Kotak Studio\n\nUSAGE:\n  kotak validate      [world.json]\n  kotak list          [world.json]\n  kotak simulate      [world.json] [--max-seconds N] [--seed N]\n                      headless bot playtest, fixed dt, state_hash in report\n  kotak set-prop      <world.json> <path> <json-value>\n                      e.g. minigame.target 15 | entity:well.color '\"#123456\"'\n  kotak add-entity    <world.json> '<entity-json>'\n  kotak remove-entity <world.json> <entity-id>\n  kotak set-target    [world.json] <n>   (legacy alias of set-prop minigame.target)\n\nAll commands print JSON. Exit 0 = ok, 1 = problem.");
        }
    }
}
