// Low-graphics web player. Slice 2a: simulation is kotak-core compiled
// to WASM (web/kotak_core.wasm) — this file is rendering + input only,
// there is no JS mirror of the game logic anymore.
'use strict';
const cv = document.getElementById('game'), ctx = cv.getContext('2d');
const hud = document.getElementById('hud');
let W = null, S = null, keys = {}, joy = {x:0, z:0}, hudTimer = 0, last = performance.now();
let ex = null; // WASM exports
const FIXED_DT_MS = 16; // must match kotak_core::FIXED_DT_MS
let accumulator = 0, lastCollected = -1, winShown = false;

async function fetchFirst(urls, asText) {
  for (const url of urls) {
    try { const r = await fetch(url); if (r.ok) return asText ? await r.text() : await r.arrayBuffer(); } catch (e) {}
  }
  throw new Error(urls[0] + ' not found — serve the project root, see README');
}
function readOut() {
  return JSON.parse(new TextDecoder().decode(
    new Uint8Array(ex.memory.buffer, ex.kotak_out_ptr(), ex.kotak_out_len())));
}
function callWithText(fn, text, ...rest) {
  const bytes = new TextEncoder().encode(text);
  const ptr = ex.kotak_alloc(bytes.length);
  new Uint8Array(ex.memory.buffer, ptr, bytes.length).set(bytes);
  const rc = fn(ptr, bytes.length, ...rest);
  ex.kotak_dealloc(ptr, bytes.length);
  const out = readOut();
  if (rc !== 0) throw new Error(out.error || 'kotak-core WASM error');
  return out;
}
async function loadCore() {
  const [worldText, wasmBytes] = await Promise.all([
    fetchFirst(['../world.json', 'world.json'], true),
    fetchFirst(['kotak_core.wasm', 'web/kotak_core.wasm'], false),
  ]);
  W = JSON.parse(worldText); // rendering data only; sim parses it in Rust
  const { instance } = await WebAssembly.instantiate(wasmBytes, {});
  ex = instance.exports;
  S = callWithText(ex.kotak_init, worldText, 1);
}
function applyState(next) {
  S = next;
  if (S.collected !== lastCollected) { lastCollected = S.collected; showHud(); }
  if (S.won && !winShown) { winShown = true;
    document.getElementById('win').style.display = 'flex'; }
}
function reset() {
  winShown = false; lastCollected = -1;
  document.getElementById('win').style.display = 'none';
  applyState((ex.kotak_reset(1), readOut()));
}
function showHud() {
  hud.textContent = `🍓 ${S.collected} / ${W.minigame.target}`;
  hud.style.opacity = 1; hudTimer = 4; // small top-right, fades when idle
}
function stepFixed() {
  const ix = (keys.d||keys.arrowright?1:0) - (keys.a||keys.arrowleft?1:0) + joy.x;
  const iz = (keys.s||keys.arrowdown?1:0) - (keys.w||keys.arrowup?1:0) + joy.z;
  ex.kotak_tick(Math.round(ix*1000), Math.round(iz*1000));
  applyState(readOut());
}
function tick(dtSeconds) {
  // Fixed-step accumulator: sim always advances in FIXED_DT_MS steps,
  // exactly like `kotak simulate` (deterministic contract, ADR-0003).
  accumulator += Math.min(dtSeconds * 1000, 250);
  while (accumulator >= FIXED_DT_MS) { stepFixed(); accumulator -= FIXED_DT_MS; }
  if (hudTimer > 0) { hudTimer -= dtSeconds; if (hudTimer <= 0) hud.style.opacity = 0; }
}
// --- rendering: flat-colour pseudo-3D boxes, no textures, blob shadows ---
function shade(hex, f) {
  const n = parseInt(hex.slice(1), 16);
  const c = [n>>16&255, n>>8&255, n&255].map(v => Math.min(255, Math.round(v*f)));
  return `rgb(${c[0]},${c[1]},${c[2]})`;
}
function draw() {
  const dpr = Math.min(window.devicePixelRatio || 1, 1.5); // capped: low graphics
  const w = innerWidth, h = innerHeight;
  if (cv.width !== w*dpr) { cv.width = w*dpr; cv.height = h*dpr; }
  ctx.setTransform(dpr,0,0,dpr,0,0);
  const scale = h > w ? w / 15 : Math.min(w / 24, h / 17); // world units visible
  const cam = S.player;
  const X = p => w/2 + (p[0]-cam[0])*scale;
  const Y = p => h/2 + (p[1]-cam[1])*scale*0.82;
  ctx.fillStyle = '#5da34a'; ctx.fillRect(0,0,w,h); // beyond-village grass, no void
  // ground
  ctx.fillStyle = W.ground.color;
  ctx.fillRect(X([-W.ground.size[0]/2,0]), Y([0,-W.ground.size[1]/2]),
               W.ground.size[0]*scale, W.ground.size[1]*scale*0.82);
  ctx.fillStyle = 'rgba(255,255,255,.10)'; // simple checker mowing stripes
  for (let i=0;i<W.ground.size[0]/4;i+=2)
    ctx.fillRect(X([-W.ground.size[0]/2+i*4,0]), Y([0,-W.ground.size[1]/2]), 4*scale, W.ground.size[1]*scale*0.82);
  const box = (pos, size, color, roof, yOff = 0) => {
    const [bw,bh,bd] = size, x = X(pos)-bw*scale/2, yBase = Y(pos)+bd*scale*0.41 - yOff*scale;
    const depthY = bd*scale*0.82, lift = bh*scale*0.9;
    ctx.fillStyle = 'rgba(0,0,0,.18)'; // blob shadow
    ctx.beginPath(); ctx.ellipse(X(pos), yBase, bw*scale*0.55, bd*scale*0.22, 0, 0, 7); ctx.fill();
    ctx.fillStyle = shade(color, 0.72); ctx.fillRect(x, yBase-lift, bw*scale, lift); // front
    ctx.fillStyle = shade(color, 0.88); // side hint
    ctx.beginPath(); ctx.moveTo(x+bw*scale, yBase-lift); ctx.lineTo(x+bw*scale+depthY*0.28, yBase-lift-depthY*0.35);
    ctx.lineTo(x+bw*scale+depthY*0.28, yBase-depthY*0.35); ctx.lineTo(x+bw*scale, yBase); ctx.fill();
    ctx.fillStyle = roof || shade(color, 1.12); // top / roof
    ctx.beginPath(); ctx.moveTo(x, yBase-lift); ctx.lineTo(x+depthY*0.28, yBase-lift-depthY*0.35);
    ctx.lineTo(x+bw*scale+depthY*0.28, yBase-lift-depthY*0.35); ctx.lineTo(x+bw*scale, yBase-lift); ctx.fill();
    if (roof) { // pitched roof ridge
      ctx.fillStyle = shade(roof, 0.85);
      ctx.beginPath(); const ry = yBase-lift-bh*scale*0.38;
      ctx.moveTo(x-4, yBase-lift); ctx.lineTo(X(pos), ry); ctx.lineTo(x+bw*scale+4, yBase-lift); ctx.fill();
    }
  };
  const drawables = W.entities.map(e => ({z: e.pos[1], fn: () => {
    if (e.kind === 'tree') { box(e.pos, [0.5, e.size[1]*0.55, 0.5], e.color);
      box(e.pos, [2.4, e.size[1]*0.55, 2.4], e.roof_color || '#3e8e4f', null, e.size[1]*0.5); }
    else if (e.kind === 'house') { box(e.pos, e.size, e.color, e.roof_color);
      ctx.fillStyle = '#6d4c2f'; const dw = 0.9*scale;
      ctx.fillRect(X(e.pos)-dw/2, Y(e.pos)+e.size[2]*scale*0.41-1.7*scale, dw, 1.7*scale);
      ctx.fillStyle = '#bfe6ff';
      ctx.fillRect(X(e.pos)-e.size[0]*scale/2+0.5*scale, Y(e.pos)-0.4*scale, 0.8*scale, 0.8*scale);
      ctx.fillRect(X(e.pos)+e.size[0]*scale/2-1.3*scale, Y(e.pos)-0.4*scale, 0.8*scale, 0.8*scale); }
    else box(e.pos, e.size, e.color);
  }}));
  for (const b of S.berries) if (b.cooldown <= 0) drawables.push({z: b.pos[1]+0.01, fn: () => {
    const bob = Math.sin(S.t*4 + b.pos[0])*0.08*scale;
    ctx.fillStyle = '#e53935'; ctx.beginPath();
    ctx.arc(X(b.pos), Y(b.pos)-0.7*scale+bob, 0.22*scale, 0, 7); ctx.fill();
    ctx.fillStyle = '#fff'; ctx.beginPath();
    ctx.arc(X(b.pos)-0.07*scale, Y(b.pos)-0.78*scale+bob, 0.07*scale, 0, 7); ctx.fill();
  }});
  const avatar = (pos, body, head, isRabbit) => {
    const bob = S.moving && !isRabbit ? Math.abs(Math.sin(S.t*10))*0.08*scale : 0;
    const x = X(pos), y = Y(pos);
    ctx.fillStyle = 'rgba(0,0,0,.2)'; ctx.beginPath();
    ctx.ellipse(x, y+0.1*scale, 0.45*scale, 0.16*scale, 0, 0, 7); ctx.fill();
    if (isRabbit) { // ears
      ctx.fillStyle = '#fff';
      ctx.fillRect(x-0.28*scale, y-2.55*scale, 0.18*scale, 0.65*scale);
      ctx.fillRect(x+0.10*scale, y-2.55*scale, 0.18*scale, 0.65*scale);
      ctx.fillStyle = '#f8bbd0';
      ctx.fillRect(x-0.23*scale, y-2.45*scale, 0.08*scale, 0.45*scale);
      ctx.fillRect(x+0.15*scale, y-2.45*scale, 0.08*scale, 0.45*scale);
    }
    ctx.fillStyle = shade(body, 0.8); // legs
    const swing = S.moving && !isRabbit ? Math.sin(S.t*10)*0.18*scale : 0;
    ctx.fillRect(x-0.34*scale, y-0.55*scale+swing*0.3, 0.28*scale, 0.55*scale);
    ctx.fillRect(x+0.06*scale, y-0.55*scale-swing*0.3, 0.28*scale, 0.55*scale);
    ctx.fillStyle = body; ctx.fillRect(x-0.42*scale, y-1.25*scale-bob, 0.84*scale, 0.75*scale); // torso
    ctx.fillStyle = head; ctx.fillRect(x-0.36*scale, y-1.95*scale-bob, 0.72*scale, 0.68*scale); // head
    ctx.fillStyle = '#222'; // eyes
    ctx.fillRect(x-0.20*scale, y-1.70*scale-bob, 0.10*scale, 0.14*scale);
    ctx.fillRect(x+0.10*scale, y-1.70*scale-bob, 0.10*scale, 0.14*scale);
    ctx.fillRect(x-0.10*scale, y-1.45*scale-bob, 0.20*scale, 0.05*scale); // smile
    if (!isRabbit) { ctx.fillStyle = '#e53935'; // cap
      ctx.fillRect(x-0.40*scale, y-2.08*scale-bob, 0.80*scale, 0.20*scale); }
  };
  drawables.push({z: S.rabbit[1], fn: () => avatar(S.rabbit, '#ffffff', '#ffffff', true)});
  drawables.push({z: S.player[1], fn: () => avatar(S.player, '#42a5f5', '#ffd54f', false)});
  drawables.sort((a,b) => a.z - b.z).forEach(d => d.fn());
}
function frame(now) {
  const dt = Math.min((now - last)/1000, 0.05); last = now;
  if (W && S) { tick(dt); draw(); }
  requestAnimationFrame(frame);
}
addEventListener('keydown', e => { keys[e.key.toLowerCase()] = true;
  if (e.key.startsWith('Arrow')) e.preventDefault(); });
addEventListener('keyup', e => keys[e.key.toLowerCase()] = false);
document.getElementById('again').onclick = reset;
// touch joystick
const joyEl = document.getElementById('joy'), stick = document.getElementById('stick');
let joyId = null;
joyEl.addEventListener('pointerdown', e => { joyId = e.pointerId; joyEl.setPointerCapture(joyId); moveJoy(e); });
joyEl.addEventListener('pointermove', e => { if (e.pointerId === joyId) moveJoy(e); });
const endJoy = () => { joyId = null; joy = {x:0,z:0}; stick.style.left='35px'; stick.style.top='35px'; };
joyEl.addEventListener('pointerup', endJoy); joyEl.addEventListener('pointercancel', endJoy);
function moveJoy(e) {
  const r = joyEl.getBoundingClientRect();
  let dx = (e.clientX - r.left - 55)/40, dz = (e.clientY - r.top - 55)/40;
  const l = Math.hypot(dx,dz); if (l > 1) { dx/=l; dz/=l; }
  joy = {x: dx, z: dz};
  stick.style.left = (35 + dx*32) + 'px'; stick.style.top = (35 + dz*32) + 'px';
}
// Agent/test hooks: lets a headless agent verify state without a human.
window.__kotak = { get state(){ return S; }, get world(){ return W; },
  teleport(x,z){ ex.kotak_teleport(Math.round(x*1000), Math.round(z*1000)); applyState(readOut()); },
  reset };
loadCore().then(() => { reset();
  const demo = new URLSearchParams(location.search).get('demo');
  if (demo === 'win') { ex.kotak_debug_set_collected(W.minigame.target - 1);
    applyState(readOut()); window.__kotak.teleport(W.berries[0][0], W.berries[0][1]); }
  if (demo === 'collect') { window.__kotak.teleport(-2.5, 4.5); }
  requestAnimationFrame(frame); })
  .catch(e => { document.getElementById('title').textContent = '⚠️ ' + e.message; });
