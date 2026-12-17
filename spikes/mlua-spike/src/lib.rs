use mlua::Lua;
use std::cell::RefCell;
pub const COMMON: &str = include_str!("../../common.luau");
pub const MINIGAME: &str = include_str!("../../minigame.luau");
pub fn make_lua() -> Lua {
    let lua = Lua::new();
    lua.load(COMMON).set_name("common.luau").exec().expect("load common");
    lua
}
pub fn tick(lua: &Lua) -> f64 {
    lua.load("return tick()").set_name("tick.luau").eval().expect("tick")
}
thread_local! { static LUA: RefCell<Option<Lua>> = const { RefCell::new(None) }; }
#[no_mangle]
pub extern "C" fn spike_tick_once() -> f64 {
    LUA.with(|c| { let mut s = c.borrow_mut(); if s.is_none() { *s = Some(make_lua()); } tick(s.as_ref().unwrap()) })
}
#[no_mangle]
pub extern "C" fn spike_run_ticks(n: u32) -> f64 {
    let lua = make_lua(); let mut h = 0.0;
    for _ in 0..n { h = tick(&lua); } h
}
