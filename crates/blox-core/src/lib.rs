//! Authoritative, deterministic game core.
//! `world.json` is the source of truth; the web player mirrors this logic
//! for slice 1, and a future WASM build will compile this crate directly.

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
        serde_json::from_str(s).map_err(|e| e.to_string())
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
    /// Agent-facing validation: returns human+machine readable problems.
    pub fn validate(&self) -> Vec<String> {
        let mut p = Vec::new();
        if self.version != 1 { p.push(format!("unsupported version {}", self.version)); }
        if self.minigame.kind != "collect_berry" {
            p.push(format!("unknown minigame kind '{}'", self.minigame.kind));
        }
        if self.minigame.target == 0 { p.push("minigame.target must be >= 1".into()); }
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
}

const PLAYER_HALF: f32 = 0.45;

impl GameState {
    pub fn new(world: &World) -> Self {
        Self {
            player: world.spawn,
            rabbit: world.rabbit.pos,
            berries: world.berries.iter().map(|p| BerryState { pos: *p, cooldown: 0.0 }).collect(),
            collected: 0, won: false, elapsed: 0.0, facing: 0.0, moving: false,
        }
    }
    pub fn restart(&mut self, world: &World) { *self = Self::new(world); }

    fn collides(world: &World, pos: Vec2) -> bool {
        world.entities.iter().filter(|e| e.collidable).any(|e| {
            (pos[0] - e.pos[0]).abs() < e.size[0] / 2.0 + PLAYER_HALF
                && (pos[1] - e.pos[1]).abs() < e.size[2] / 2.0 + PLAYER_HALF
        })
    }

    /// One deterministic tick. Same inputs + dt => same result (agent playtests).
    pub fn tick(&mut self, world: &World, input: Input, dt: f32) {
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
}

/// Headless agent playtest: a greedy bot walks to the nearest visible berry.
/// Proves the minigame is finishable without a human or a GUI.
pub fn simulate_bot(world: &World, max_seconds: f32) -> SimReport {
    let mut s = GameState::new(world);
    let dt = 1.0 / 60.0;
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
            Input { x: -(t[1]-s.player[1])/d, z: (t[0]-s.player[0])/d }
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
    #[test] fn deterministic_ticks() {
        let w = default_world();
        let run = || { let mut s = GameState::new(&w);
            for i in 0..300 { s.tick(&w, Input { x: (i as f32).sin(), z: -1.0 }, 1.0/60.0); }
            (s.player, s.collected) };
        assert_eq!(run(), run());
    }
}
