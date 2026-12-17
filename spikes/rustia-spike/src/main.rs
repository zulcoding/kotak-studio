use rustia::RustiaBuilder;
use rustia_spike::{make_vm, run_ticks_seed, tick, MINIGAME};
use std::time::Instant;

fn pct(sorted: &[f64], p: f64) -> f64 {
    let i = ((sorted.len() as f64 * p) as usize).min(sorted.len() - 1);
    sorted[i]
}
fn main() {
    // Determinism + bench: 1000 ticks, time each
    let mut vm = make_vm();
    let mut times = Vec::new();
    let mut hash = 0.0;
    for _ in 0..1000 {
        let t = Instant::now();
        hash = tick(&mut vm);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("rustia native tick200 p50={:.4}ms p99={:.4}ms max={:.4}ms hash1000={:.0}",
        pct(&times, 0.50), pct(&times, 0.99), times[times.len()-1], hash);

    // Minigame + error quality
    let mut vm = RustiaBuilder::deterministic().build().unwrap();
    let msg: String = vm.load(MINIGAME).source_name("minigame.luau").eval().unwrap();
    println!("rustia minigame: {msg}");
    let err = vm.load("local x: number = nil\nreturn x.y").source_name("bad.luau").eval::<f64>();
    println!("rustia error: {}", err.unwrap_err().report());
    let syn = vm.load("if true then return").source_name("syntax.luau").eval::<f64>();
    println!("rustia syntax error: {}", syn.unwrap_err().report());

    // Sandbox fuel: infinite loop
    let mut vm = RustiaBuilder::deterministic().fuel(200_000).build().unwrap();
    let t = Instant::now();
    let r = vm.load("while true do end").source_name("loop.luau").exec();
    println!("rustia fuel loop: err={} elapsed={:.3}ms", r.is_err(), t.elapsed().as_secs_f64()*1000.0);
    if let Err(e) = r { println!("rustia fuel error: {}", e.report()); }

    // Sandbox memory: allocation bomb, 8 MiB cap
    let mut vm = RustiaBuilder::deterministic().memory_limit_bytes(8*1024*1024).fuel(50_000_000).build().unwrap();
    let t = Instant::now();
    let r = vm.load("local t={} for i=1,100000000 do t[i]={i,i+1,i+2,i+3, string.rep('x',i%97+1)} end return #t")
        .source_name("bomb.luau").eval::<f64>();
    println!("rustia mem bomb: err={} elapsed={:.3}ms", r.is_err(), t.elapsed().as_secs_f64()*1000.0);
    if let Err(e) = r { println!("rustia mem error: {}", e.report()); }
    println!("rustia host alive after sandbox tests");

    // P2-01 fuel-first: realistic per-tick fuel (200k) + 8 MiB memory cap.
    // The earlier slow trip used fuel=50M, i.e. memory cap alone. With the
    // planned slice-2c budget, fuel must stop allocation churn first.
    for budget in [200_000u64, 50_000] {
      for (name, src) in [
        ("table-bomb", "local t={} for i=1,100000000 do t[i]={i,i+1,i+2,i+3, string.rep('x',i%97+1)} end return #t"),
        ("string-churn", "local s='' for i=1,100000000 do s=s..string.rep('x',1024) end return #s"),
        ("single-huge-rep", "return #string.rep('x', 64*1024*1024)"),
      ] {
        let mut vm = RustiaBuilder::deterministic()
            .fuel(budget).memory_limit_bytes(8*1024*1024).build().unwrap();
        let t = Instant::now();
        let r = vm.load(src).source_name("bomb-fuel-first.luau").eval::<f64>();
        println!("rustia fuel-first fuel={budget} {name}: err={} elapsed={:.3}ms", r.is_err(), t.elapsed().as_secs_f64()*1000.0);
        if let Err(e) = r { println!("rustia fuel-first fuel={budget} {name} error: {}", e.report()); }
      }
    }
    println!("rustia host alive after fuel-first tests");

    // Fuel sizing: smallest budget that still runs one tick200.
    for budget in [10_000u64, 25_000, 50_000, 100_000, 200_000] {
        let mut vm = RustiaBuilder::deterministic().fuel(budget).build().unwrap();
        let load = vm.load(rustia_spike::COMMON).source_name("common.luau").exec();
        let r = load.and_then(|_| vm.load("return tick()").source_name("tick.luau").eval::<f64>());
        println!("rustia tick200 fuel={budget} ok={}", r.is_ok());
    }

    // P2-02 determinism repeated: 3 seeds x 5 native runs, 1,000 ticks each.
    for seed in [42u32, 7, 123_456] {
        let hashes: Vec<f64> = (0..5).map(|_| run_ticks_seed(1000, seed)).collect();
        let identical = hashes.iter().all(|h| *h == hashes[0]);
        println!("rustia determinism native seed={seed} runs=5 hash={:.0} identical={identical}", hashes[0]);
    }
}
