//! Authoritative, deterministic game core.
//! `world.json` is the source of truth. Slice 2a compiles this crate to
//! WASM for the web player, so there is exactly one simulation: native
//! (CLI/studio/tests) and web run the same tick code.

#[cfg(target_arch = "wasm32")]
mod wasm;

/// Fixed simulation step (slice 2a deterministic contract): every client
/// (CLI simulate, GPUI studio, web WASM) steps the sim in whole
/// `FIXED_DT_MS` increments, never with a variable frame dt.
pub const FIXED_DT_MS: u32 = 16;
pub const FIXED_DT: f32 = FIXED_DT_MS as f32 / 1000.0;
/// Current world.json schema version (see docs/WORLD_SCHEMA_V1.md).
pub const SCHEMA_VERSION: u32 = 1;

use serde::{Deserialize, Serialize};

pub type Vec2 = [f32; 2];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ground { pub size: Vec2, pub color: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rabbit { pub name: String, pub pos: Vec2, pub color: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Minigame {
    pub kind: String,
    pub target: u32,
    #[serde(default = "default_radius")] pub collect_radius: f32,
    #[serde(default = "default_respawn")] pub respawn_seconds: f32,
    #[serde(default = "default_speed")] pub player_speed: f32,
}
fn default_schema_version() -> u32 { SCHEMA_VERSION }
fn default_radius() -> f32 { 1.3 }
fn default_respawn() -> f32 { 8.0 }
fn default_speed() -> f32 { 6.5 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entity {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub pos: Vec2,          // [x, z] centre
    pub size: [f32; 3],     // [w, h, d]
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roof_color: Option<String>,
    #[serde(default)] pub collidable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct World {
    pub name: String,
    /// Schema version of the world format. Missing = legacy slice-1 file,
    /// treated as 1; any other value is rejected (see WORLD_SCHEMA_V1.md).
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub version: u32,
    pub ground: Ground,
    pub spawn: Vec2,
    pub rabbit: Rabbit,
    pub minigame: Minigame,
    pub entities: Vec<Entity>,
    pub berries: Vec<Vec2>,
}

impl World {
    pub fn from_json(s: &str) -> Result<Self, String> {
        let w: Self = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if w.schema_version != SCHEMA_VERSION {
            return Err(format!(
                "unsupported schema_version {} (this build supports {})",
                w.schema_version, SCHEMA_VERSION
            ));
        }
        Ok(w)
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
    /// Agent-facing validation: returns human+machine readable problems.
    pub fn validate(&self) -> Vec<String> {
        let mut p = Vec::new();
        if self.schema_version != SCHEMA_VERSION {
            p.push(format!("unsupported schema_version {} (supported: {})", self.schema_version, SCHEMA_VERSION));
        }
        if self.version != 1 { p.push(format!("unsupported version {}", self.version)); }
        if self.minigame.kind != "collect_berry" {
            p.push(format!("unknown minigame kind '{}'", self.minigame.kind));
        }
        if self.minigame.target == 0 { p.push("minigame.target must be >= 1".into()); }
        // Non-finite floats serialize as JSON null and cannot be read
        // back, so they are always a validation problem (Dot P2).
        let finite = |p: &mut Vec<String>, name: &str, v: f32| {
            if !v.is_finite() { p.push(format!("{name} must be finite, got {v}")); }
        };
        finite(&mut p, "ground.size[0]", self.ground.size[0]);
        finite(&mut p, "ground.size[1]", self.ground.size[1]);
        finite(&mut p, "spawn[0]", self.spawn[0]);
        finite(&mut p, "spawn[1]", self.spawn[1]);
        finite(&mut p, "rabbit.pos[0]", self.rabbit.pos[0]);
        finite(&mut p, "rabbit.pos[1]", self.rabbit.pos[1]);
        finite(&mut p, "minigame.collect_radius", self.minigame.collect_radius);
        finite(&mut p, "minigame.respawn_seconds", self.minigame.respawn_seconds);
        finite(&mut p, "minigame.player_speed", self.minigame.player_speed);
        for e in &self.entities {
            for (i, v) in e.pos.iter().enumerate() {
                finite(&mut p, &format!("entity '{}' pos[{i}]", e.id), *v);
            }
            for (i, v) in e.size.iter().enumerate() {
                finite(&mut p, &format!("entity '{}' size[{i}]", e.id), *v);
            }
        }
        for (i, b) in self.berries.iter().enumerate() {
            finite(&mut p, &format!("berry {i} pos[0]"), b[0]);
            finite(&mut p, &format!("berry {i} pos[1]"), b[1]);
        }
        if self.berries.is_empty() { p.push("no berries placed".into()); }
        if (self.berries.len() as u32) < self.minigame.target && self.minigame.respawn_seconds <= 0.0 {
            p.push("berries < target and respawn disabled: minigame cannot be finished".into());
        }
        let (hw, hd) = (self.ground.size[0] / 2.0, self.ground.size[1] / 2.0);
        let inside = |v: Vec2| v[0].abs() <= hw && v[1].abs() <= hd;
        if !inside(self.spawn) { p.push("spawn is outside ground".into()); }
        let mut ids = std::collections::HashSet::new();
        for e in &self.entities {
            if !ids.insert(&e.id) { p.push(format!("duplicate entity id '{}'", e.id)); }
            if !inside(e.pos) { p.push(format!("entity '{}' is outside ground", e.id)); }
            if e.size.iter().any(|s| *s <= 0.0) { p.push(format!("entity '{}' has non-positive size", e.id)); }
        }
        for (i, b) in self.berries.iter().enumerate() {
            if !inside(*b) { p.push(format!("berry {i} is outside ground")); }
        }
        p
    }
    /// The one edit operation slice 1 exposes to CLI, studio and (later) MCP.
    pub fn set_target(&mut self, target: u32) -> Result<(), String> {
        if target == 0 { return Err("target must be >= 1".into()); }
        self.minigame.target = target;
        Ok(())
    }

    /// Generic agent edit (slice 2a): set one property by dotted path.
    /// Supported: `name`, `spawn`, `minigame.target|collect_radius|
    /// respawn_seconds|player_speed`, `rabbit.name|pos|color`,
    /// `ground.color`, `entity:<id>.name|kind|pos|size|color|roof_color|
    /// collidable`. Value is JSON. Unknown paths/types are errors, never
    /// silently ignored.
    pub fn set_prop(&mut self, path: &str, value: &serde_json::Value) -> Result<(), String> {
        fn as_str(v: &serde_json::Value, p: &str) -> Result<String, String> {
            v.as_str().map(|s| s.to_string()).ok_or_else(|| format!("{p} must be a string"))
        }
        fn as_f32(v: &serde_json::Value, p: &str) -> Result<f32, String> {
            // Reject non-finite / out-of-f32-range BEFORE mutating: an
            // infinite f32 serializes as JSON null, which then fails to
            // parse back — the edit would brick the world file (Dot P2).
            let n = v.as_f64().ok_or_else(|| format!("{p} must be a number"))?;
            let f = n as f32;
            if !n.is_finite() || !f.is_finite() {
                return Err(format!("{p} must be a finite number within f32 range, got {n}"));
            }
            Ok(f)
        }
        fn as_vec<const N: usize>(v: &serde_json::Value, p: &str) -> Result<[f32; N], String> {
            let a = v.as_array().ok_or_else(|| format!("{p} must be an array of {N} numbers"))?;
            if a.len() != N { return Err(format!("{p} must have {N} numbers")); }
            let mut out = [0f32; N];
            for (i, x) in a.iter().enumerate() { out[i] = as_f32(x, p)?; }
            Ok(out)
        }
        if let Some(rest) = path.strip_prefix("entity:") {
            let (id, field) = rest.rsplit_once('.')
                .ok_or_else(|| format!("entity path must be entity:<id>.<field>, got '{path}'"))?;
            let e = self.entities.iter_mut().find(|e| e.id == id)
                .ok_or_else(|| format!("no entity with id '{id}'"))?;
            match field {
                "name" => e.name = as_str(value, path)?,
                "kind" => e.kind = as_str(value, path)?,
                "color" => e.color = as_str(value, path)?,
                "roof_color" => e.roof_color = if value.is_null() { None } else { Some(as_str(value, path)?) },
                "pos" => e.pos = as_vec(value, path)?,
                "size" => e.size = as_vec(value, path)?,
                "collidable" => e.collidable = value.as_bool()
                    .ok_or_else(|| format!("{path} must be a boolean"))?,
                _ => return Err(format!("unknown entity field '{field}'")),
            }
            return Ok(());
        }
        match path {
            "name" => self.name = as_str(value, path)?,
            "spawn" => self.spawn = as_vec(value, path)?,
            "ground.color" => self.ground.color = as_str(value, path)?,
            "rabbit.name" => self.rabbit.name = as_str(value, path)?,
            "rabbit.color" => self.rabbit.color = as_str(value, path)?,
            "rabbit.pos" => self.rabbit.pos = as_vec(value, path)?,
            "minigame.target" => {
                let n = value.as_u64().ok_or("minigame.target must be a positive integer")?;
                self.set_target(u32::try_from(n).map_err(|_| "minigame.target too large")?)?;
            }
            "minigame.collect_radius" => self.minigame.collect_radius = as_f32(value, path)?,
            "minigame.respawn_seconds" => self.minigame.respawn_seconds = as_f32(value, path)?,
            "minigame.player_speed" => self.minigame.player_speed = as_f32(value, path)?,
            _ => return Err(format!("unknown property path '{path}'")),
        }
        Ok(())
    }

    /// Generic agent edit: add one entity (id must be new).
    pub fn add_entity(&mut self, e: Entity) -> Result<(), String> {
        if e.id.is_empty() { return Err("entity id must not be empty".into()); }
        if self.entities.iter().any(|x| x.id == e.id) {
            return Err(format!("entity id '{}' already exists", e.id));
        }
        if e.pos.iter().chain(e.size.iter()).any(|v| !v.is_finite()) {
            return Err(format!("entity '{}' pos/size must be finite numbers within f32 range", e.id));
        }
        self.entities.push(e);
        Ok(())
    }

    /// Generic agent edit: remove one entity by id.
    pub fn remove_entity(&mut self, id: &str) -> Result<Entity, String> {
        let i = self.entities.iter().position(|e| e.id == id)
            .ok_or_else(|| format!("no entity with id '{id}'"))?;
        Ok(self.entities.remove(i))
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Input { pub x: f32, pub z: f32 } // -1..=1 each

#[derive(Debug, Clone)]
pub struct BerryState { pub pos: Vec2, pub cooldown: f32 } // >0 = hidden, respawning

#[derive(Debug, Clone)]
pub struct GameState {
    pub player: Vec2,
    pub rabbit: Vec2,
    pub berries: Vec<BerryState>,
    pub collected: u32,
    pub won: bool,
    pub elapsed: f32,
    pub facing: f32, // radians, for rendering
    pub moving: bool,
    /// Deterministic RNG state (xorshift32), seeded explicitly.
    pub rng: u32,
    /// Whole fixed steps taken; part of the deterministic contract.
    pub ticks: u64,
}

/// xorshift32: tiny, identical on native and WASM (integer-only).
pub fn rng_next(state: &mut u32) -> u32 {
    let mut x = if *state == 0 { 0x9E37_79B9 } else { *state };
    x ^= x << 13; x ^= x >> 17; x ^= x << 5;
    *state = x; x
}

const PLAYER_HALF: f32 = 0.45;

impl GameState {
    pub fn new(world: &World) -> Self { Self::with_seed(world, 1) }
    pub fn with_seed(world: &World, seed: u32) -> Self {
        Self {
            player: world.spawn,
            rabbit: world.rabbit.pos,
            berries: world.berries.iter().map(|p| BerryState { pos: *p, cooldown: 0.0 }).collect(),
            collected: 0, won: false, elapsed: 0.0, facing: 0.0, moving: false,
            rng: if seed == 0 { 0x9E37_79B9 } else { seed }, ticks: 0,
        }
    }
    pub fn restart(&mut self, world: &World) { *self = Self::with_seed(world, self.rng); }

    /// FNV-1a hash over quantized state. Identical seed + inputs + fixed
    /// dt must give identical hash native and WASM; floats are quantized
    /// to milli-units so last-bit platform differences cannot flip it.
    pub fn state_hash(&self) -> String {
        fn mix(h: &mut u64, v: u64) {
            for b in v.to_le_bytes() { *h ^= b as u64; *h = h.wrapping_mul(0x100_0000_01b3); }
        }
        fn q(x: f32) -> u64 { (x * 1000.0).round() as i64 as u64 }
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        mix(&mut h, q(self.player[0])); mix(&mut h, q(self.player[1]));
        mix(&mut h, q(self.rabbit[0])); mix(&mut h, q(self.rabbit[1]));
        mix(&mut h, self.collected as u64); mix(&mut h, self.won as u64);
        mix(&mut h, self.ticks); mix(&mut h, self.rng as u64);
        for b in &self.berries { mix(&mut h, q(b.cooldown)); }
        format!("{h:016x}")
    }

    fn collides(world: &World, pos: Vec2) -> bool {
        world.entities.iter().filter(|e| e.collidable).any(|e| {
            (pos[0] - e.pos[0]).abs() < e.size[0] / 2.0 + PLAYER_HALF
                && (pos[1] - e.pos[1]).abs() < e.size[2] / 2.0 + PLAYER_HALF
        })
    }

    /// One deterministic tick. Same inputs + dt => same result (agent playtests).
    pub fn tick(&mut self, world: &World, input: Input, dt: f32) {
        self.ticks += 1;
        rng_next(&mut self.rng);
        self.elapsed += dt;
        let len = (input.x * input.x + input.z * input.z).sqrt();
        self.moving = len > 0.01;
        if self.moving {
            let (dx, dz) = (input.x / len.max(1.0), input.z / len.max(1.0));
            self.facing = dx.atan2(dz);
            let step = world.minigame.player_speed * dt;
            // Axis-separated movement gives simple wall sliding.
            let nx = [self.player[0] + dx * step, self.player[1]];
            if !Self::collides(world, nx) { self.player = nx; }
            let nz = [self.player[0], self.player[1] + dz * step];
            if !Self::collides(world, nz) { self.player = nz; }
            let (hw, hd) = (world.ground.size[0] / 2.0 - PLAYER_HALF, world.ground.size[1] / 2.0 - PLAYER_HALF);
            self.player[0] = self.player[0].clamp(-hw, hw);
            self.player[1] = self.player[1].clamp(-hd, hd);
        }
        for b in &mut self.berries {
            if b.cooldown > 0.0 { b.cooldown -= dt; continue; }
            let d = dist(self.player, b.pos);
            if d <= world.minigame.collect_radius {
                b.cooldown = world.minigame.respawn_seconds.max(0.001);
                if !self.won {
                    self.collected += 1;
                    if self.collected >= world.minigame.target { self.won = true; }
                }
            }
        }
        if self.won {
            // Rabbit follows, stopping a little behind the player.
            let target = [self.player[0] - self.facing.sin() * 1.6, self.player[1] - self.facing.cos() * 1.6];
            let d = dist(self.rabbit, target);
            if d > 0.1 {
                let step = (world.minigame.player_speed * 0.92 * dt).min(d);
                self.rabbit[0] += (target[0] - self.rabbit[0]) / d * step;
                self.rabbit[1] += (target[1] - self.rabbit[1]) / d * step;
            }
        }
    }
}

pub fn dist(a: Vec2, b: Vec2) -> f32 { ((a[0]-b[0]).powi(2) + (a[1]-b[1]).powi(2)).sqrt() }

#[derive(Debug, Clone, Serialize)]
pub struct SimReport {
    pub won: bool, pub collected: u32, pub target: u32,
    pub seconds: f32, pub player: Vec2, pub rabbit: Vec2,
    pub rabbit_following: bool,
    /// Deterministic contract (slice 2a): seed + fixed dt + final hash.
    pub seed: u32, pub dt_ms: u32, pub ticks: u64, pub state_hash: String,
}

/// Headless agent playtest: a greedy bot walks to the nearest visible berry.
/// Proves the minigame is finishable without a human or a GUI.
pub fn simulate_bot(world: &World, max_seconds: f32) -> SimReport {
    simulate_bot_seeded(world, max_seconds, 1)
}

/// Bot playtest under the deterministic contract: fixed `FIXED_DT_MS`
/// steps and an explicit RNG seed (used for the bot's sidestep choice).
pub fn simulate_bot_seeded(world: &World, max_seconds: f32, seed: u32) -> SimReport {
    let mut s = GameState::with_seed(world, seed);
    let dt = FIXED_DT;
    let mut stuck = 0.0f32;
    let mut last = s.player;
    while !s.won && s.elapsed < max_seconds {
        let target = s.berries.iter().filter(|b| b.cooldown <= 0.0)
            .min_by(|a, b| dist(s.player, a.pos).partial_cmp(&dist(s.player, b.pos)).unwrap())
            .map(|b| b.pos);
        let Some(t) = target else { s.tick(world, Input::default(), dt); continue; };
        let d = dist(s.player, t).max(0.001);
        // If wedged on a collider, sidestep perpendicular for a moment.
        let input = if stuck > 0.4 {
            let sign = if s.rng & 1 == 0 { 1.0 } else { -1.0 };
            Input { x: sign * -(t[1]-s.player[1])/d, z: sign * (t[0]-s.player[0])/d }
        } else {
            Input { x: (t[0]-s.player[0])/d, z: (t[1]-s.player[1])/d }
        };
        s.tick(world, input, dt);
        if dist(s.player, last) < 0.001 { stuck += dt; } else { stuck = 0.0; }
        if stuck > 0.9 { stuck = 0.0; }
        last = s.player;
    }
    // Let the rabbit catch up so the report can prove following works.
    for _ in 0..180 { s.tick(world, Input::default(), dt); }
    SimReport {
        won: s.won, collected: s.collected, target: world.minigame.target,
        seconds: (s.elapsed * 100.0).round() / 100.0,
        player: s.player, rabbit: s.rabbit,
        rabbit_following: s.won && dist(s.player, s.rabbit) < 3.0,
        seed, dt_ms: FIXED_DT_MS, ticks: s.ticks, state_hash: s.state_hash(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn default_world() -> World {
        World::from_json(include_str!("../../../world.json")).expect("world.json parses")
    }
    #[test] fn default_world_is_valid() {
        assert_eq!(default_world().validate(), Vec::<String>::new());
    }
    #[test] fn validation_catches_bad_target() {
        let mut w = default_world(); w.minigame.target = 0;
        assert!(w.validate().iter().any(|p| p.contains("target")));
        assert!(w.set_target(0).is_err());
        assert!(w.set_target(5).is_ok() && w.minigame.target == 5);
    }
    #[test] fn player_moves_and_is_clamped() {
        let w = default_world(); let mut s = GameState::new(&w);
        for _ in 0..600 { s.tick(&w, Input { x: 1.0, z: 0.0 }, 1.0/60.0); }
        assert!(s.player[0] > w.spawn[0] + 5.0);
        assert!(s.player[0] <= w.ground.size[0]/2.0);
    }
    #[test] fn collision_blocks_house() {
        let w = default_world(); let mut s = GameState::new(&w);
        s.player = [-13.0, -2.0]; // south of Rumah Merah, walk north into it
        for _ in 0..300 { s.tick(&w, Input { x: 0.0, z: -1.0 }, 1.0/60.0); }
        assert!(s.player[1] > -8.0, "player entered house: {:?}", s.player);
    }
    #[test] fn collect_berry_and_win_rabbit_follows() {
        let mut w = default_world(); w.minigame.target = 1;
        let mut s = GameState::new(&w);
        s.player = w.berries[0];
        s.tick(&w, Input::default(), 1.0/60.0);
        assert_eq!(s.collected, 1); assert!(s.won);
        for _ in 0..600 { s.tick(&w, Input { x: 1.0, z: 0.0 }, 1.0/60.0); }
        assert!(dist(s.player, s.rabbit) < 3.5, "rabbit did not follow");
    }
    #[test] fn bot_finishes_default_minigame() {
        let r = simulate_bot(&default_world(), 180.0);
        assert!(r.won, "bot failed: {r:?}");
        assert!(r.rabbit_following, "rabbit not following: {r:?}");
    }
    #[test] fn schema_version_enforced() {
        let w = default_world();
        assert_eq!(w.schema_version, SCHEMA_VERSION);
        let bad = w.to_json().replace("\"schema_version\": 1", "\"schema_version\": 99");
        let err = World::from_json(&bad).unwrap_err();
        assert!(err.contains("unsupported schema_version 99"), "{err}");
        // Legacy slice-1 file without the field still loads as v1.
        let legacy = w.to_json().replace("\"schema_version\": 1,", "");
        assert_eq!(World::from_json(&legacy).unwrap().schema_version, 1);
    }
    #[test] fn generic_entity_ops() {
        let mut w = default_world();
        w.set_prop("minigame.target", &serde_json::json!(3)).unwrap();
        assert_eq!(w.minigame.target, 3);
        w.set_prop("entity:well.color", &serde_json::json!("#123456")).unwrap();
        assert_eq!(w.entities.iter().find(|e| e.id == "well").unwrap().color, "#123456");
        assert!(w.set_prop("nope.nope", &serde_json::json!(1)).is_err());
        assert!(w.set_prop("entity:ghost.color", &serde_json::json!("#000")).is_err());
        let e: Entity = serde_json::from_value(serde_json::json!({
            "id":"sign-1","kind":"sign","name":"Papan","pos":[1.0,2.0],
            "size":[1.0,1.0,0.2],"color":"#a1887f","collidable":false})).unwrap();
        w.add_entity(e.clone()).unwrap();
        assert!(w.add_entity(e).is_err(), "duplicate id must fail");
        assert_eq!(w.remove_entity("sign-1").unwrap().id, "sign-1");
        assert!(w.remove_entity("sign-1").is_err());
        assert_eq!(w.validate(), Vec::<String>::new());
    }
    #[test] fn non_finite_edit_rejected_world_unchanged() {
        // Dot P2 regression: 1e300 is a finite f64 but overflows f32 to
        // infinity, which serializes as JSON null and bricks the file.
        let mut w = default_world();
        let before = w.to_json();
        for (path, value) in [
            ("minigame.player_speed", serde_json::json!(1e300)),
            ("minigame.collect_radius", serde_json::json!(-1e300)),
            ("spawn", serde_json::json!([1e300, 0.0])),
            ("entity:well.pos", serde_json::json!([0.0, 1e300])),
            ("entity:well.size", serde_json::json!([1.0, 1e300, 1.0])),
        ] {
            let err = w.set_prop(path, &value).unwrap_err();
            assert!(err.contains("finite"), "{path}: {err}");
        }
        assert_eq!(w.to_json(), before, "rejected edits must not mutate");
        assert_eq!(w.validate(), Vec::<String>::new());
        // add-entity with an overflowing coordinate is rejected too.
        let e: Entity = serde_json::from_str(
            r##"{"id":"bad-1","kind":"sign","name":"Bad","pos":[1e300,0.0],
                "size":[1.0,1.0,1.0],"color":"#000000"}"##).unwrap();
        assert!(w.add_entity(e).is_err());
        assert_eq!(w.to_json(), before);
        // A world that somehow holds a non-finite value fails validate().
        w.minigame.player_speed = f32::INFINITY;
        assert!(w.validate().iter().any(|p| p.contains("player_speed")), "{:?}", w.validate());
    }
    #[test] fn seeded_simulate_hash_stable() {
        let w = default_world();
        let a = simulate_bot_seeded(&w, 180.0, 42);
        let b = simulate_bot_seeded(&w, 180.0, 42);
        assert!(a.won && a.rabbit_following, "{a:?}");
        assert_eq!(a.state_hash, b.state_hash);
        assert_eq!(a.dt_ms, FIXED_DT_MS);
        assert_eq!(a.seed, 42);
        assert!(a.ticks > 0);
    }
    #[test] fn deterministic_ticks() {
        let w = default_world();
        let run = || { let mut s = GameState::new(&w);
            for i in 0..300 { s.tick(&w, Input { x: (i as f32).sin(), z: -1.0 }, 1.0/60.0); }
            (s.player, s.collected) };
        assert_eq!(run(), run());
    }
}
