import { initAssistant } from './assistant.js?v=ba40f85';
import { initScenarios } from './scenario.js?v=ba40f85';
// app.js: wires engine, workspace, windows, terminals, palette, simulation and file handling.
import { createEngine } from './engine.js?v=ba40f85';
import { Workspace, linkKey } from './workspace.js?v=ba40f85';
import { WindowManager } from './windows.js?v=ba40f85';
import { Terminal } from './terminal.js?v=ba40f85';
import { buildDeviceWindow } from './devwin.js?v=ba40f85';
import { SimPanel, protoColor } from './sim.js?v=ba40f85';
import { createCommandLog, buildLogView } from './cmdlog.js?v=ba40f85';
import { iconSvg, GLYPHS, KINDS, isHost } from './icons.js?v=ba40f85';

const $ = (s, r = document) => r.querySelector(s);
const lsGet = (k) => { try { return localStorage.getItem(k); } catch (e) { return null; } };
const lsSet = (k, v) => { try { localStorage.setItem(k, v); } catch (e) { } };

// ---------- theme ----------
const root = document.documentElement;
{ const t = lsGet('netsim.theme'); if (t === 'light' || t === 'dark') root.dataset.theme = t; }
const effectiveDark = () => root.dataset.theme ? root.dataset.theme === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
$('#btn-theme').addEventListener('click', () => { const t = effectiveDark() ? 'light' : 'dark'; root.dataset.theme = t; lsSet('netsim.theme', t); });

// ---------- toast ----------
let toastT;
function toast(msg, kind = 'err') {
  const t = $('#toast'); t.textContent = msg; t.className = 'show ' + (kind === 'err' ? '' : kind);
  clearTimeout(toastT); toastT = setTimeout(() => t.classList.remove('show'), 4000);
}

const engine = await createEngine();
const cmdlog = createCommandLog(engine);
if (engine.kind === 'mock') { const b = document.createElement('span'); b.className = 'clock'; b.textContent = 'mock engine'; b.style.marginLeft = '0'; $('#toolbar').append(b); }

const ws = new Workspace($('#ws'), {
  deviceClick: (id, x, y) => deviceClick(id, x, y),
  linkClick: (key) => linkClick(key),
  emptyClick: (x, y) => emptyClick(x, y),
  layoutChanged: () => { dirty = true; },
});
const wm = new WindowManager($('#windows'));
const terminals = new Map();
const devices = new Map();
let state = { time: 0, devices: [], links: [] };
let dirty = false;

const getDevice = (id) => devices.get(id);
const getTerminal = (id) => { let t = terminals.get(id); if (!t) { t = new Terminal(engine, id, { label: (getDevice(id)?.name || '') + ' console input' }); terminals.set(id, t); } return t; };
const nameOf = (id) => devices.get(id)?.name ?? ('#' + id);
const ctx = { engine, getDevice, getTerminal, refresh: () => refresh(), toast, cmdlog };

function refresh() {
  state = engine.state();
  devices.clear(); for (const d of state.devices) devices.set(d.id, d);
  ws.setState(state);
  for (const [key, w] of wm.wins) {
    const id = w.devId; if (id === undefined) continue;
    const d = devices.get(id);
    if (!d) { wm.close(key); continue; }
    w.setTitle(d.name); if (w.content) w.content.tick();
  }
  for (const id of [...terminals.keys()]) if (!devices.has(id)) terminals.delete(id);
}

// ---------- device windows ----------
function openDevice(id) {
  const d = devices.get(id); if (!d) return;
  const key = 'dev' + id;
  if (wm.get(key)) { wm.focus(wm.get(key)); return; }
  const content = buildDeviceWindow(ctx, id);
  const w = wm.open({ key, title: d.name, content: content.el, w: 580, h: 460 });
  w.devId = id; w.content = content; content.tick();
}

// ---------- command log (all devices) ----------
function openCmdLog() {
  if (wm.get('cmdlog')) { wm.focus(wm.get('cmdlog')); return; }
  const v = buildLogView(cmdlog, null);
  wm.open({ key: 'cmdlog', title: 'Command log (all devices)', content: v.el, w: 640, h: 440, onClose: () => v.destroy() });
  v.render();
}

// ---------- tools ----------
let tool = 'select', cableType = 'auto', armed = null, cable = null;
function setTool(t) {
  tool = t; ws.setTool(t === 'cable' ? 'cable' : t);
  document.querySelectorAll('.tbtn[data-tool]').forEach(b => b.classList.toggle('on', b.dataset.tool === t));
  if (t !== 'cable') { cable = null; ws.setHighlight(null); }
  if (t === 'cable') armed = null;
  closePicker(); syncPalette(); hint();
}
function hint() {
  const h = $('#hint'); let s = '';
  if (armed) s = 'Click the workspace to place a ' + KINDS[armed].label + '. Esc cancels.';
  else if (tool === 'cable') s = cable ? 'Now click the second device (' + nameOf(cable.a) + ' ' + cable.short + ' selected). Esc cancels.' : 'Cable: click a device, then choose a port.';
  else if (tool === 'delete') s = 'Delete: click a device or a cable.';
  h.hidden = !s; h.textContent = s;
}
document.querySelectorAll('.tbtn[data-tool]').forEach(b => b.addEventListener('click', () => { armed = null; setTool(tool === b.dataset.tool && tool !== 'select' ? 'select' : b.dataset.tool); }));
$('#z-in').addEventListener('click', () => ws.zoomBy(1.25));
$('#z-out').addEventListener('click', () => ws.zoomBy(0.8));
$('#z-fit').addEventListener('click', () => ws.fit());
$('#lbl').addEventListener('click', (e) => { const on = e.currentTarget.getAttribute('aria-pressed') !== 'true'; e.currentTarget.setAttribute('aria-pressed', on); e.currentTarget.classList.toggle('on', on); ws.setLabels(on); });

function placeDevice(kind, x, y) {
  const id = engine.addDevice(kind, '');
  if (id < 0) { toast(engine.lastError() || 'Could not add device'); return; }
  ws.layout.set(id, { x: Math.round(x), y: Math.round(y) }); dirty = true; refresh();
}
function deviceClick(id, x, y) {
  if (armed) { armed = null; syncPalette(); hint(); }
  if (tool === 'select') openDevice(id);
  else if (tool === 'delete') {
    wm.close('dev' + id);
    if (engine.removeDevice(id) !== 0) toast(engine.lastError() || 'Could not delete');
    terminals.delete(id); dirty = true; refresh();
  } else if (tool === 'cable') showPicker(id, x, y);
}
function linkClick(key) {
  if (tool !== 'delete') return;
  const l = state.links.find(l => linkKey(l) === key); if (!l) return;
  if (engine.disconnect(l.a, l.pa) !== 0) toast(engine.lastError() || 'Could not remove cable');
  dirty = true; refresh();
}
function emptyClick(x, y) {
  closePicker();
  if (armed) { const p = ws.clientToWorld(x, y); placeDevice(armed, p.x, p.y); armed = null; syncPalette(); hint(); }
}

// ---------- cabling ----------
let picker = null;
function closePicker() { if (picker) { picker.remove(); picker = null; document.removeEventListener('pointerdown', outside, true); } }
function outside(e) { if (picker && !picker.contains(e.target)) closePicker(); }
function showPicker(id, x, y) {
  closePicker();
  const d = devices.get(id); if (!d) return;
  const p = document.createElement('div'); p.className = 'picker'; p.setAttribute('role', 'dialog'); p.setAttribute('aria-label', 'Choose a port on ' + d.name);
  const h4 = document.createElement('h4'); h4.textContent = d.name + ': choose a port' + (cable ? ' (cable from ' + nameOf(cable.a) + ' ' + cable.short + ')' : ''); p.append(h4);
  const g = document.createElement('div'); g.className = 'pgrid' + (d.ports.length <= 3 ? ' wide' : ''); p.append(g);
  for (const pt of d.ports) {
    const b = document.createElement('button'); b.type = 'button';
    const dot = document.createElement('i'); const lab = document.createElement('span');
    lab.textContent = d.ports.length <= 3 ? pt.name : pt.short;
    if (pt.peer) { b.disabled = true; dot.className = 'used'; b.title = 'In use: connected to ' + nameOf(pt.peer.id) + ' ' + pt.peer.port; lab.textContent += ' (used)'; } else b.title = pt.name;
    b.append(dot, lab);
    b.addEventListener('click', () => { closePicker(); pick(id, pt); });
    g.append(b);
  }
  document.body.append(p); picker = p;
  const r = p.getBoundingClientRect();
  p.style.left = Math.max(4, Math.min(x + 12, innerWidth - r.width - 4)) + 'px';
  p.style.top = Math.max(4, Math.min(y + 12, innerHeight - r.height - 4)) + 'px';
  setTimeout(() => document.addEventListener('pointerdown', outside, true), 0);
  const first = g.querySelector('button:not(:disabled)'); if (first) first.focus({ preventScroll: true });
}
function pick(id, port) {
  if (!cable) { cable = { a: id, pa: port.name, short: port.short }; ws.setHighlight(id); hint(); return; }
  const A = cable; cable = null; ws.setHighlight(null);
  const r = engine.connect(A.a, A.pa, id, port.name);
  if (!r.ok) toast(r.error || engine.lastError() || 'Could not connect');
  else {
    refresh();
    const l = state.links.find(l => (l.a === A.a && l.pa === A.pa && l.b === id && l.pb === port.name) || (l.b === A.a && l.pb === A.pa && l.a === id && l.pa === port.name));
    if (l) ws.cables.set(linkKey(l), cableType);
    dirty = true; refresh();
  }
  hint();
}

// ---------- palette ----------
const CATS = [
  { id: 'routers', name: 'Routers', glyph: GLYPHS.routers, items: [{ kind: 'router' }] },
  { id: 'switches', name: 'Switches', glyph: GLYPHS.switches, items: [{ kind: 'switch' }, { kind: 'l3switch' }] },
  { id: 'end', name: 'End Devices', glyph: GLYPHS.end, items: [{ kind: 'pc' }, { kind: 'laptop' }, { kind: 'server' }] },
  { id: 'conn', name: 'Connections', glyph: GLYPHS.conn, items: [
    { cable: 'auto', label: 'Auto', desc: 'Automatic cable (connection type is chosen for you)', glyph: GLYPHS.auto },
    { cable: 'straight', label: 'Straight', desc: 'Copper straight-through cable', glyph: GLYPHS.straight },
    { cable: 'cross', label: 'Cross-over', desc: 'Copper cross-over cable (drawn dashed)', glyph: GLYPHS.cross },
    { cable: 'console', label: 'Console', desc: 'Console cable (drawn light blue)', glyph: GLYPHS.console }] },
];
const DESC = { router: '2911 Router', switch: '2960 Switch', l3switch: '3560 Layer 3 Switch', pc: 'PC', laptop: 'Laptop', server: 'Server' };
let cat = CATS[0];
const catsEl = $('#cats'), modelsEl = $('#models'), catName = $('#catname');
CATS.forEach(c => {
  const b = document.createElement('button'); b.className = 'cat'; b.type = 'button'; b.title = c.name; b.setAttribute('aria-label', c.name); b.innerHTML = c.glyph; b.dataset.id = c.id;
  b.addEventListener('click', () => { cat = c; renderModels(); syncPalette(); });
  catsEl.append(b);
});
function renderModels() {
  modelsEl.textContent = '';
  for (const it of cat.items) {
    const b = document.createElement('button'); b.type = 'button'; b.className = 'model';
    const label = it.kind ? KINDS[it.kind].label : it.label; const desc = it.kind ? DESC[it.kind] : it.desc;
    b.innerHTML = (it.kind ? iconSvg(it.kind, 40) : it.glyph) + '<span></span>'; b.lastChild.textContent = label;
    b.title = desc + (it.kind ? ' (drag onto the workspace, or click then click the workspace)' : ''); b.setAttribute('aria-label', desc);
    b.dataset.key = it.kind || it.cable;
    b.addEventListener('mouseenter', () => { catName.textContent = cat.name + ': ' + desc; });
    b.addEventListener('mouseleave', () => { catName.textContent = cat.name; });
    if (it.kind) paletteDrag(b, it.kind); else b.addEventListener('click', () => { cableType = it.cable; setTool('cable'); });
    modelsEl.append(b);
  }
  catName.textContent = cat.name;
}
function syncPalette() {
  catsEl.querySelectorAll('.cat').forEach(b => b.classList.toggle('on', b.dataset.id === cat.id));
  modelsEl.querySelectorAll('.model').forEach(b => b.classList.toggle('on', (tool === 'cable' && b.dataset.key === cableType && cat.id === 'conn') || (armed && b.dataset.key === armed)));
}
function paletteDrag(btn, kind) {
  let st = null;
  btn.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 && e.pointerType === 'mouse') return;
    btn.setPointerCapture(e.pointerId); st = { x: e.clientX, y: e.clientY, ghost: null };
  });
  btn.addEventListener('pointermove', (e) => {
    if (!st) return;
    if (!st.ghost && Math.hypot(e.clientX - st.x, e.clientY - st.y) > 6) { st.ghost = document.createElement('div'); st.ghost.className = 'ghost'; st.ghost.innerHTML = iconSvg(kind, 56); document.body.append(st.ghost); }
    if (st.ghost) { st.ghost.style.left = e.clientX + 'px'; st.ghost.style.top = e.clientY + 'px'; }
  });
  const end = (e, cancel) => {
    if (!st) return; const s = st; st = null; if (s.ghost) s.ghost.remove();
    if (cancel) return;
    if (s.ghost) {
      const r = $('#ws').getBoundingClientRect();
      if (e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom) { const p = ws.clientToWorld(e.clientX, e.clientY); placeDevice(kind, p.x, p.y); }
    } else {
      if (tool !== 'select') setTool('select');
      armed = armed === kind ? null : kind; syncPalette(); hint();
    }
  };
  btn.addEventListener('pointerup', (e) => end(e, false));
  btn.addEventListener('pointercancel', (e) => end(e, true));
}
renderModels(); syncPalette();

// ---------- mode / simulation ----------
let mode = 'realtime', playing = false, speed = 1, acc = 0, scenOpen = false;
const sim = new SimPanel($('#sim'), nameOf);
function updateSide() {
  const side = $('#side'), showScen = scenOpen, showSim = !scenOpen && mode === 'sim';
  side.hidden = !(showScen || showSim); $('#scen').hidden = !showScen; $('#sim').hidden = !showSim;
}
function setMode(m) {
  mode = m; playing = false; engine.capture(m === 'sim' ? 1 : 0);
  $('#m-rt').classList.toggle('on', m === 'realtime'); $('#m-rt').setAttribute('aria-pressed', m === 'realtime');
  $('#m-sim').classList.toggle('on', m === 'sim'); $('#m-sim').setAttribute('aria-pressed', m === 'sim');
  if (m === 'realtime') ws.clearAnims();
  updateSide(); syncPlay();
}
function syncPlay() { $('#s-play').classList.toggle('primary', playing); $('#s-pause').classList.toggle('primary', !playing); }
$('#m-rt').addEventListener('click', () => setMode('realtime'));
$('#m-sim').addEventListener('click', () => setMode('sim'));
$('#s-play').addEventListener('click', () => { playing = true; syncPlay(); });
$('#s-pause').addEventListener('click', () => { playing = false; syncPlay(); });
$('#s-step').addEventListener('click', () => { playing = false; syncPlay(); engine.step(); drainCapture(); refresh(); });
$('#s-clear').addEventListener('click', () => { sim.clear(); ws.clearAnims(); });
$('#speed').addEventListener('change', (e) => { speed = +e.target.value; });
let scen = null;
$('#btn-scen').addEventListener('click', () => { scenOpen = !scenOpen; updateSide(); if (scenOpen) scen.open(); });
$('#scen-x').addEventListener('click', () => { scenOpen = false; updateSide(); });
function drainCapture() {
  const evs = engine.captureRead(); if (!evs || !evs.length) return;
  sim.add(evs);
  const ms = Math.min(900, Math.max(150, 800 / speed));
  for (const ev of evs.slice(-40)) ws.envelope(ev.from, ev.to, protoColor(ev.proto), ms, ev.dropped);
}

// ---------- save / load ----------
function snapshot() {
  const layout = {}, cables = {}; const ids = new Set(state.devices.map(d => d.id));
  for (const [id, p] of ws.layout) if (ids.has(id)) layout[id] = { x: Math.round(p.x), y: Math.round(p.y) };
  for (const l of state.links) { const k = linkKey(l), c = ws.cables.get(k); if (c && c !== 'auto') cables[k] = c; }
  const o = { format: 'netsim-1', sim: engine.save(), layout, cables };
  const sc = scen && scen.state(); if (sc) o.scenario = sc;
  if (cmdlog.entries().length) o.cmdlog = cmdlog.entries();
  return o;
}
function applyLoad(obj) {
  if (!obj || obj.format !== 'netsim-1' || !obj.sim) { toast('Not an Uplink file'); return false; }
  const r = engine.load(obj.sim);
  if (!r.ok) { toast('Load failed: ' + r.error); return false; }
  resetUi();
  for (const id in (obj.layout || {})) ws.layout.set(+id, { x: +obj.layout[id].x || 0, y: +obj.layout[id].y || 0 });
  for (const k in (obj.cables || {})) ws.cables.set(k, obj.cables[k]);
  cmdlog.set(obj.cmdlog); refresh(); ws.fit(); return true;
}
function resetUi() { for (const k of [...wm.wins.keys()]) wm.close(k); terminals.clear(); ws.reset(); sim.clear(); cable = null; armed = null; closePicker(); hint(); }
const AUTOKEY = 'netsim.autosave.' + engine.kind;
let lastSaved = '';
function autosave() {
  try {
    const snap = snapshot(), s = JSON.stringify(snap);
    if (s === lastSaved) return;
    try { localStorage.setItem(AUTOKEY, s); lastSaved = s; }
    catch (e) { // storage full: the network matters more than the command log
      if (snap.cmdlog) { delete snap.cmdlog; const s2 = JSON.stringify(snap); localStorage.setItem(AUTOKEY, s2); lastSaved = s2; }
    }
  } catch (e) { }
}
function download(name, text) {
  const a = document.createElement('a'); a.href = URL.createObjectURL(new Blob([text], { type: 'application/json' })); a.download = name; document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 2000);
}

// ---------- compact codes ("Send to Claude", #lab= links) ----------
const b64u = (bytes) => { let s = ''; for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000)); return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, ''); };
const unb64u = (s) => { s = s.replace(/-/g, '+').replace(/_/g, '/'); while (s.length % 4) s += '='; const b = atob(s); const u = new Uint8Array(b.length); for (let i = 0; i < b.length; i++) u[i] = b.charCodeAt(i); return u; };
async function pipe(bytes, stream) { return new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(stream)).arrayBuffer()); }
async function makeCode() {
  if (!engine.exportCompact) throw new Error('Not available in the demo engine');
  const pos = [...ws.layout].filter(([id]) => state.devices.some(d => d.id === id)).map(([id, p]) => id + ':' + Math.round(p.x / 10) + ',' + Math.round(p.y / 10)).join(';');
  const text = engine.exportCompact() + (pos ? '#L ' + pos + '\n' : '');
  return 'ns1.' + b64u(await pipe(new TextEncoder().encode(text), new CompressionStream('deflate-raw')));
}
async function loadCode(code, forScenario) {
  if (!forScenario && scen) scen.leave();
  code = String(code).trim();
  const m = code.match(/(?:#lab=|^)(ns1\.[A-Za-z0-9_-]+)/); if (!m) throw new Error('Not an Uplink code');
  const text = new TextDecoder().decode(await pipe(unb64u(m[1].slice(4)), new DecompressionStream('deflate-raw')));
  const r = engine.importCompact(text); if (!r.ok) throw new Error(r.error);
  resetUi(); cmdlog.clear();
  const L = text.split('\n').find(l => l.startsWith('#L '));
  if (L) for (const part of L.slice(3).split(';')) { const [id, xy] = part.split(':'); const [x, y] = (xy || '').split(','); if (id && x !== undefined) ws.layout.set(+id, { x: +x * 10, y: +y * 10 }); }
  refresh(); ws.fit(); dirty = true; return true;
}
async function copyText(t) {
  try { await navigator.clipboard.writeText(t); return true; } catch (e) {
    const ta = document.createElement('textarea'); ta.value = t; document.body.append(ta); ta.select(); let ok = false; try { ok = document.execCommand('copy'); } catch (e2) { } ta.remove(); return ok;
  }
}
const fm = $('#filemenu');
const closeMenu = () => { fm.hidden = true; $('#btn-file').setAttribute('aria-expanded', 'false'); };
$('#btn-file').addEventListener('click', (e) => { e.stopPropagation(); fm.hidden = !fm.hidden; $('#btn-file').setAttribute('aria-expanded', String(!fm.hidden)); if (!fm.hidden) fm.querySelector('button').focus(); });
document.addEventListener('click', (e) => { if (!fm.contains(e.target)) closeMenu(); });
fm.addEventListener('click', (e) => {
  const a = e.target.dataset && e.target.dataset.act; if (!a) return; closeMenu();
  if (a === 'new') { if (state.devices.length && !confirm('Start a new network? Unsaved changes will be lost.')) return; scen.leave(); engine.init(); resetUi(); cmdlog.clear(); refresh(); ws.fit(); dirty = true; }
  else if (a === 'cmdlog') openCmdLog();
  else if (a === 'open') { $('#file-in').value = ''; $('#file-in').click(); }
  else if (a === 'save') { download('network.json', JSON.stringify(snapshot())); }
  else if (a === 'send') { makeCode().then(async c => { const ok = await copyText(c); toast(ok ? `Code copied (${c.length} characters). Paste it to Claude.` : 'Could not copy. Code: ' + c, 'info'); }).catch(err => toast(err.message)); }
  else if (a === 'assist') assistant.toggle();
  else if (a === 'assist-forget') assistant.forget();
  else if (a === 'code') { const c = prompt('Paste an Uplink code or lab link:'); if (c) loadCode(c).catch(err => toast('Could not open code: ' + err.message)); }
});
$('#file-in').addEventListener('change', async (e) => {
  const f = e.target.files[0]; if (!f) return;
  try { const o = JSON.parse(await f.text()); if (applyLoad(o)) { scen.leave(); if (o.scenario) resumeScen(o.scenario); } } catch (err) { toast('Could not read file: ' + err.message); }
});

// ---------- keyboard ----------
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') { if (picker || cable || armed || tool !== 'select') { closePicker(); armed = null; cable = null; ws.setHighlight(null); setTool('select'); } closeMenu(); return; }
  const t = e.target; if (t.closest && t.closest('input, textarea, select, [contenteditable]') || e.ctrlKey || e.metaKey || e.altKey) return;
  if (e.key === 'v' || e.key === 'V') setTool('select'); else if (e.key === 'd' || e.key === 'D') setTool('delete');
});

// ---------- main loop ----------
let last = performance.now(), lastState = 0, lastAuto = performance.now();
const fmt = (ms) => { const s = ms / 1000; return Math.floor(s / 60) + ':' + (s % 60).toFixed(1).padStart(4, '0'); };
const clock = $('#clock');
function frame(now) {
  const dt = Math.min(now - last, 100); last = now;
  const running = mode === 'realtime' || playing;
  if (running) {
    acc += dt * speed; const ms = Math.floor(acc); acc -= ms;
    if (ms > 0) engine.tick(ms);
  }
  if (mode === 'sim') drainCapture();
  for (const t of terminals.values()) t.poll();
  if (now - lastState > 100) {
    lastState = now; refresh(); clock.textContent = fmt(engine.time());
    if (now - lastAuto > 4000) { lastAuto = now; autosave(); }
  }
  ws.frame(now);
  requestAnimationFrame(frame);
}
addEventListener('beforeunload', autosave);
addEventListener('pagehide', autosave);
document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'hidden') autosave(); });

// restore
try { const s = lsGet(AUTOKEY); if (s) { lastSaved = s; if (!applyLoad(JSON.parse(s))) { toast('Could not restore the autosaved network', 'info'); engine.init(); resetUi(); } } } catch (e) { engine.init(); resetUi(); }
refresh(); ws.fit(); setMode('realtime');
scen = initScenarios({ showCmdLog: openCmdLog, root: $('#scen'), engine, loadCode: (c) => loadCode(c, true), makeCode, toast, hasWork: () => state.devices.length > 0, rtRoot: $('#rt-slot') });
const resumeScen = (st) => { if (!st) return; scen.resume(st).then(ok => { if (ok) { scenOpen = true; updateSide(); } }).catch(() => { }); };
resumeScen(scen.saved());
const openLabHash = (initial) => {
  if (location.hash.startsWith('#lab=')) loadCode(location.hash).then(() => toast('Lab loaded', 'info')).catch(err => toast('Could not open lab link: ' + err.message));
  else if (location.hash.startsWith('#scenario=')) { const id = decodeURIComponent(location.hash.slice(10)); scenOpen = true; updateSide(); if (initial === true && scen.saved() && scen.saved().id === id) return; scen.startById(id).catch(err => toast('Could not open scenario: ' + err.message)); }
};
openLabHash(true);
addEventListener('hashchange', openLabHash);
requestAnimationFrame(frame);
const badge = (() => { const b = document.createElement('span'); b.id = 'assist-badge'; b.hidden = true; clock.parentElement.insertBefore(b, clock); return b; })();
const assistant = initAssistant({ cmdlog, scen, engine, ws, getTerminal, refresh, makeCode, loadCode, toast, setBadge: (text, st) => { badge.hidden = !text; badge.textContent = text; badge.dataset.state = st; } });
window.netsim = { cmdlog, scen, engine, ws, wm, refresh, snapshot, applyLoad, terminals, makeCode, loadCode, assistant };
