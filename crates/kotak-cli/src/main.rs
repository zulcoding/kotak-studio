//! Agent-first CLI: every command prints JSON (except --help) so an AI
//! agent can drive the studio without a GUI. Exit 0 = ok, 1 = problem.

use kotak_core::{simulate_bot, World};
use std::process::exit;

fn load(path: &str) -> World {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| { println!("{}", serde_json::json!({"ok":false,"error":format!("read {path}: {e}")})); exit(1) });
    World::from_json(&text)
        .unwrap_or_else(|e| { println!("{}", serde_json::json!({"ok":false,"error":format!("parse {path}: {e}")})); exit(1) })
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
            let r = simulate_bot(&w, max);
            println!("{}", serde_json::json!({"ok": r.won, "report": r}));
            if !r.won { exit(1) }
        }
        "set-target" => {
            let path = args.get(1).map(|s| s.as_str()).unwrap_or("world.json");
            let n: u32 = args.get(2).and_then(|s| s.parse().ok())
                .unwrap_or_else(|| { println!("{}", serde_json::json!({"ok":false,"error":"usage: kotak set-target <world.json> <n>"})); exit(1) });
            let mut w = load(path);
            if let Err(e) = w.set_target(n) {
                println!("{}", serde_json::json!({"ok":false,"error":e})); exit(1);
            }
            std::fs::write(path, w.to_json() + "\n")
                .unwrap_or_else(|e| { println!("{}", serde_json::json!({"ok":false,"error":e.to_string()})); exit(1) });
            println!("{}", serde_json::json!({"ok":true,"target":n,"path":path}));
        }
        _ => {
            println!("kotak — agent-first CLI for Kotak Studio\n\nUSAGE:\n  kotak validate   [world.json]\n  kotak list       [world.json]\n  kotak simulate   [world.json] [--max-seconds N]   headless bot playtest\n  kotak set-target [world.json] <n>                  edit minigame target\n\nAll commands print JSON. Exit 0 = ok, 1 = problem.");
        }
    }
}
