//! Raw WASM exports for the web player (slice 2a).
//!
//! No wasm-bindgen/wasm-pack: the surface is tiny (JSON in, JSON out,
//! fixed-step tick), so plain `extern "C"` exports + a small JS loader
//! keep the bundle small and the toolchain to plain `cargo build
//! --target wasm32-unknown-unknown`. See ADR-0003.
//!
//! Protocol: JS allocates input bytes with `kotak_alloc`, writes UTF-8,
//! calls an entry point, then reads the JSON result from
//! `kotak_out_ptr`/`kotak_out_len`. Return 0 = ok, 1 = error (out buffer
//! holds `{"ok":false,"error":...}`).

use crate::{simulate_bot_seeded, GameState, Input, World, FIXED_DT};
use std::cell::RefCell;

thread_local! {
    static WORLD: RefCell<Option<World>> = const { RefCell::new(None) };
    static STATE: RefCell<Option<GameState>> = const { RefCell::new(None) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn set_out(s: String) { OUT.with(|o| *o.borrow_mut() = s.into_bytes()); }
fn set_err(e: String) -> i32 {
    set_out(serde_json::json!({"ok": false, "error": e}).to_string());
    1
}
unsafe fn read_str(ptr: *const u8, len: usize) -> String {
    let bytes = std::slice::from_raw_parts(ptr, len);
    String::from_utf8_lossy(bytes).into_owned()
}
fn state_json(w: &World, s: &GameState) -> String {
    serde_json::json!({
        "ok": true,
        "player": s.player, "rabbit": s.rabbit,
        "facing": s.facing, "moving": s.moving,
        "collected": s.collected, "target": w.minigame.target,
        "won": s.won, "t": s.elapsed, "ticks": s.ticks,
        "state_hash": s.state_hash(),
        "berries": s.berries.iter().map(|b| serde_json::json!({
            "pos": b.pos, "cooldown": b.cooldown
        })).collect::<Vec<_>>(),
    }).to_string()
}

#[no_mangle]
pub extern "C" fn kotak_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

#[no_mangle]
pub unsafe extern "C" fn kotak_dealloc(ptr: *mut u8, len: usize) {
    drop(Vec::from_raw_parts(ptr, 0, len));
}

#[no_mangle]
pub extern "C" fn kotak_out_ptr() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn kotak_out_len() -> usize {
    OUT.with(|o| o.borrow().len())
}

/// Load world.json text and start a fresh game with `seed`.
#[no_mangle]
pub unsafe extern "C" fn kotak_init(ptr: *const u8, len: usize, seed: u32) -> i32 {
    match World::from_json(&read_str(ptr, len)) {
        Ok(w) => {
            let problems = w.validate();
            if !problems.is_empty() {
                return set_err(format!("invalid world: {}", problems.join("; ")));
            }
            let s = GameState::with_seed(&w, seed);
            set_out(state_json(&w, &s));
            WORLD.with(|x| *x.borrow_mut() = Some(w));
            STATE.with(|x| *x.borrow_mut() = Some(s));
            0
        }
        Err(e) => set_err(e),
    }
}

/// Advance exactly one fixed step (FIXED_DT_MS). Input axes are milli-units
/// (-1000..=1000) so the boundary stays integer-exact.
#[no_mangle]
pub extern "C" fn kotak_tick(ix_milli: i32, iz_milli: i32) -> i32 {
    WORLD.with(|w| STATE.with(|s| {
        let (w, s) = (&*w.borrow(), &mut *s.borrow_mut());
        match (w, s) {
            (Some(w), Some(s)) => {
                s.tick(w, Input { x: ix_milli as f32 / 1000.0, z: iz_milli as f32 / 1000.0 }, FIXED_DT);
                set_out(state_json(w, s));
                0
            }
            _ => set_err("kotak_init not called".into()),
        }
    }))
}

#[no_mangle]
pub extern "C" fn kotak_reset(seed: u32) -> i32 {
    WORLD.with(|w| STATE.with(|s| {
        let (w, s) = (&*w.borrow(), &mut *s.borrow_mut());
        match (w, s) {
            (Some(w), Some(s)) => {
                *s = GameState::with_seed(w, seed);
                set_out(state_json(w, s));
                0
            }
            _ => set_err("kotak_init not called".into()),
        }
    }))
}

/// Agent/test hook (window.__kotak.teleport): milli-unit coordinates.
#[no_mangle]
pub extern "C" fn kotak_teleport(x_milli: i32, z_milli: i32) -> i32 {
    WORLD.with(|w| STATE.with(|s| {
        let (w, s) = (&*w.borrow(), &mut *s.borrow_mut());
        match (w, s) {
            (Some(w), Some(s)) => {
                s.player = [x_milli as f32 / 1000.0, z_milli as f32 / 1000.0];
                set_out(state_json(w, s));
                0
            }
            _ => set_err("kotak_init not called".into()),
        }
    }))
}

/// Demo/test hook only (?demo=win): set collected count directly.
#[no_mangle]
pub extern "C" fn kotak_debug_set_collected(n: u32) -> i32 {
    WORLD.with(|w| STATE.with(|s| {
        let (w, s) = (&*w.borrow(), &mut *s.borrow_mut());
        match (w, s) {
            (Some(w), Some(s)) => {
                s.collected = n;
                set_out(state_json(w, s));
                0
            }
            _ => set_err("kotak_init not called".into()),
        }
    }))
}

/// Headless bot playtest, same code path as `kotak simulate --seed`.
/// Lets CI prove native and WASM produce the identical state_hash.
#[no_mangle]
pub unsafe extern "C" fn kotak_simulate(ptr: *const u8, len: usize, seed: u32, max_seconds: u32) -> i32 {
    match World::from_json(&read_str(ptr, len)) {
        Ok(w) => {
            let r = simulate_bot_seeded(&w, max_seconds as f32, seed);
            set_out(serde_json::json!({"ok": r.won, "report": r}).to_string());
            0
        }
        Err(e) => set_err(e),
    }
}
