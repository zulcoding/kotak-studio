import { readFileSync } from "node:fs";
const path = process.argv[2];
const bytes = readFileSync(path);
const { instance } = await WebAssembly.instantiate(bytes, {});
const { spike_tick_once, spike_run_ticks, spike_run_ticks_seed } = instance.exports;
// warmup + determinism
const hash1000 = spike_run_ticks(1000);
let times = [];
let h = 0;
for (let i = 0; i < 1000; i++) {
  const t = performance.now();
  h = spike_tick_once();
  times.push(performance.now() - t);
}
times.sort((a, b) => a - b);
const pct = (p) => times[Math.min(times.length - 1, Math.floor(times.length * p))];
console.log(`${path} wasm tick200 p50=${pct(0.5).toFixed(4)}ms p99=${pct(0.99).toFixed(4)}ms max=${times[times.length-1].toFixed(4)}ms hash1000=${hash1000} lastTickHash=${h}`);
// P2-02 determinism repeated: 3 seeds x 5 WASM runs, 1,000 ticks each.
for (const seed of [42, 7, 123456]) {
  const hashes = Array.from({ length: 5 }, () => spike_run_ticks_seed(1000, seed));
  const identical = hashes.every((x) => x === hashes[0]);
  console.log(`rustia determinism wasm seed=${seed} runs=5 hash=${hashes[0]} identical=${identical}`);
}
