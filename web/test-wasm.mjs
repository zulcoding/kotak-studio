// CI/local check: WASM simulate must produce the same state_hash as the
// native CLI for the same seed (slice 2a deterministic contract).
// Usage: node web/test-wasm.mjs [seed]   (prints the WASM report JSON)
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const seed = Number(process.argv[2] || 42);
const wasm = readFileSync(join(root, 'web/kotak_core.wasm'));
const world = readFileSync(join(root, 'world.json'));
const { instance } = await WebAssembly.instantiate(wasm, {});
const ex = instance.exports;
const ptr = ex.kotak_alloc(world.length);
new Uint8Array(ex.memory.buffer, ptr, world.length).set(world);
const rc = ex.kotak_simulate(ptr, world.length, seed, 180);
const out = new TextDecoder().decode(
  new Uint8Array(ex.memory.buffer, ex.kotak_out_ptr(), ex.kotak_out_len()));
console.log(out);
const report = JSON.parse(out);
if (rc !== 0 || !report.ok || !report.report.won) process.exit(1);
