use mlua::{Lua, VmState};
use mlua_spike::{make_lua, tick, MINIGAME};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;
fn pct(s: &[f64], p: f64) -> f64 { s[((s.len() as f64 * p) as usize).min(s.len()-1)] }
fn main() {
    let lua = make_lua();
    let mut times = Vec::new(); let mut hash = 0.0;
    for _ in 0..1000 {
        let t = Instant::now(); hash = tick(&lua);
        times.push(t.elapsed().as_secs_f64()*1000.0);
    }
    times.sort_by(|a,b| a.partial_cmp(b).unwrap());
    println!("mlua native tick200 p50={:.4}ms p99={:.4}ms max={:.4}ms hash1000={:.0}",
        pct(&times,0.5), pct(&times,0.99), times[times.len()-1], hash);
    let lua = Lua::new();
    let msg: String = lua.load(MINIGAME).set_name("minigame.luau").eval().unwrap();
    println!("mlua minigame: {msg}");
    let err = lua.load("local x: number = nil\nreturn x.y").set_name("bad.luau").eval::<f64>();
    println!("mlua error: {}", err.unwrap_err());
    let syn = lua.load("if true then return").set_name("syntax.luau").eval::<f64>();
    println!("mlua syntax error: {}", syn.unwrap_err());
    // Sandbox: instruction hook budget
    let lua = Lua::new();
    let count = Rc::new(Cell::new(0u64));
    let c = count.clone();
    lua.set_interrupt(move |_| {
        let n = c.get() + 1; c.set(n);
        if n >= 200_000 { Err(mlua::Error::runtime("interrupt budget exhausted")) }
        else { Ok(VmState::Continue) }
    });
    let t = Instant::now();
    let r = lua.load("while true do end").set_name("loop.luau").exec();
    println!("mlua hook loop: err={} elapsed={:.3}ms msg={:?}", r.is_err(),
        t.elapsed().as_secs_f64()*1000.0, r.err().map(|e| e.to_string()));
    // Sandbox memory cap 8 MiB
    let lua = Lua::new();
    lua.set_memory_limit(8*1024*1024).unwrap();
    let t = Instant::now();
    let r = lua.load("local t={} for i=1,100000000 do t[i]={i,i+1,i+2,i+3, string.rep('x',i%97+1)} end return #t")
        .set_name("bomb.luau").eval::<f64>();
    println!("mlua mem bomb: err={} elapsed={:.3}ms msg={:?}", r.is_err(),
        t.elapsed().as_secs_f64()*1000.0, r.err().map(|e| e.to_string()));
    println!("mlua host alive after sandbox tests");
}
