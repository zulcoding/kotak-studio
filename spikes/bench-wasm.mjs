import { readFileSync } from "node:fs";
const path = process.argv[2];
const bytes = readFileSync(path);
const { instance } = await WebAssembly.instantiate(bytes, {});
const { spike_tick_once, spike_run_ticks } = instance.exports;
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
