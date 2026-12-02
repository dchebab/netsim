// workspace.js: SVG logical workspace: pan/zoom, devices, cables, link lights, envelopes.
import { ICONS } from './icons.js?v=ba40f85';
const NS = 'http://www.w3.org/2000/svg';
const sv = (tag, attrs = {}, parent) => { const e = document.createElementNS(NS, tag); for (const k in attrs) e.setAttribute(k, attrs[k]); if (parent) parent.append(e); return e; };
export const linkKey = (l) => `${l.a}|${l.pa}|${l.b}|${l.pb}`;
const DOT = 40;   // distance of the status dot from the device center

export class Workspace {
  constructor(svg, hooks) {
    this.svg = svg; this.h = hooks; svg.classList.add('labels');
    this.view = { x: 0, y: 0, k: 1 };
    this.layout = new Map();         // id -> {x,y}
    this.cables = new Map();         // link key -> cable type
    this.tool = 'select';
    this.showLabels = true;
    this.devEls = new Map(); this.linkEls = new Map(); this.devInfo = new Map();
    this.anims = []; this.pointers = new Map(); this.drag = null; this.highlight = null;
    this.vp = sv('g', {}, svg);
    this.gLinks = sv('g', {}, this.vp); this.gEnv = sv('g', {}, this.vp); this.gDevs = sv('g', {}, this.vp);
    this.armed = null;
    svg.addEventListener('pointerdown', (e) => this.down(e));
    svg.addEventListener('pointermove', (e) => this.move(e));
    svg.addEventListener('pointerup', (e) => this.up(e));
    svg.addEventListener('pointercancel', (e) => this.up(e, true));
    svg.addEventListener('wheel', (e) => { e.preventDefault(); const r = svg.getBoundingClientRect(); this.zoomAt(e.clientX - r.left, e.clientY - r.top, Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0015))); }, { passive: false });
    svg.addEventListener('contextmenu', (e) => e.preventDefault());
    this.apply();
  }
  apply() { const v = this.view; this.vp.setAttribute('transform', `translate(${v.x} ${v.y}) scale(${v.k})`); this.svg.style.setProperty('--k', v.k); const g = 40 * v.k; this.svg.style.backgroundSize = `${g}px ${g}px`; this.svg.style.backgroundPosition = `${v.x}px ${v.y}px`; }
  clientToWorld(cx, cy) { const r = this.svg.getBoundingClientRect(); return { x: (cx - r.left - this.view.x) / this.view.k, y: (cy - r.top - this.view.y) / this.view.k }; }
  zoomAt(px, py, f) { const v = this.view, k = Math.min(3, Math.max(0.25, v.k * f)); f = k / v.k; v.x = px - (px - v.x) * f; v.y = py - (py - v.y) * f; v.k = k; this.apply(); }
  zoomBy(f) { const r = this.svg.getBoundingClientRect(); this.zoomAt(r.width / 2, r.height / 2, f); }
  fit() {
    const r = this.svg.getBoundingClientRect(); const pts = [...this.devEls.keys()].map(id => this.layout.get(id)).filter(Boolean);
    if (!pts.length || !r.width) { this.view = { x: 0, y: 0, k: 1 }; this.apply(); return; }
    const x0 = Math.min(...pts.map(p => p.x)) - 70, x1 = Math.max(...pts.map(p => p.x)) + 70, y0 = Math.min(...pts.map(p => p.y)) - 70, y1 = Math.max(...pts.map(p => p.y)) + 90;
    const k = Math.min(1.5, Math.max(0.25, Math.min(r.width / (x1 - x0), r.height / (y1 - y0))));
    this.view = { k, x: (r.width - (x0 + x1) * k) / 2, y: (r.height - (y0 + y1) * k) / 2 }; this.apply();
  }
  setTool(t) { this.tool = t; this.svg.dataset.tool = t; }
  setLabels(on) { this.showLabels = on; this.svg.classList.toggle('labels', on); }
  setHighlight(id) { this.highlight = id; this.devEls.forEach((g, i) => g.classList.toggle('pending', i === id)); }

  // ---- pointer handling ----
  down(e) {
    if (e.pointerType === 'mouse' && e.button !== 0 && e.button !== 1) return;
    this.svg.setPointerCapture(e.pointerId);
    this.pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (this.pointers.size === 2) { this.drag = null; this.pinch = this.pinchInfo(); return; }
    const t = e.target.closest ? e.target : null;
    const dev = t && t.closest('.dev'), lnk = t && t.closest('.link');
    this.drag = { type: dev ? 'dev' : lnk ? 'link' : 'pan', id: dev ? +dev.dataset.id : null, link: lnk ? lnk.dataset.key : null,
      sx: e.clientX, sy: e.clientY, moved: false, ox: this.view.x, oy: this.view.y, start: dev ? { ...this.layout.get(+dev.dataset.id) } : null, ev: e };
  }
  pinchInfo() { const [a, b] = [...this.pointers.values()]; return { d: Math.hypot(a.x - b.x, a.y - b.y) || 1, cx: (a.x + b.x) / 2, cy: (a.y + b.y) / 2 }; }
  move(e) {
    if (!this.pointers.has(e.pointerId)) return;
    this.pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (this.pointers.size >= 2 && this.pinch) {
      const n = this.pinchInfo(), r = this.svg.getBoundingClientRect();
      this.view.x += n.cx - this.pinch.cx; this.view.y += n.cy - this.pinch.cy;
      this.zoomAt(n.cx - r.left, n.cy - r.top, n.d / this.pinch.d); this.pinch = n; return;
    }
    const d = this.drag; if (!d) return;
    const dx = e.clientX - d.sx, dy = e.clientY - d.sy;
    if (!d.moved && Math.hypot(dx, dy) < 5) return;
    d.moved = true;
    if (d.type === 'pan') { this.view.x = d.ox + dx; this.view.y = d.oy + dy; this.apply(); }
    else if (d.type === 'dev' && this.tool === 'select') { this.layout.set(d.id, { x: d.start.x + dx / this.view.k, y: d.start.y + dy / this.view.k }); this.placeDevice(d.id); }
    else if (d.type !== 'dev') { }
  }
  up(e, cancel) {
    this.pointers.delete(e.pointerId);
    if (this.pointers.size < 2) this.pinch = null;
    const d = this.drag; this.drag = null;
    if (!d || cancel) return;
    if (d.moved) { if (d.type === 'dev' && this.tool === 'select') this.h.layoutChanged(); return; }
    if (this.pointers.size) return;
    if (d.type === 'dev') this.h.deviceClick(d.id, e.clientX, e.clientY);
    else if (d.type === 'link') this.h.linkClick(d.link);
    else this.h.emptyClick(e.clientX, e.clientY);
  }

  // ---- rendering ----
  deviceAt(id) { return this.layout.get(id); }
  // Place devices that have no position yet like a network diagram: routers on top, switches in the
  // middle, end devices at the bottom, each centered under what it's cabled to.
  ensureLayout(devices) {
    const missing = devices.filter(d => !this.layout.has(d.id));
    if (!missing.length) return;
    const byId = new Map(devices.map(d => [d.id, d]));
    const tier = d => d.kind === 'router' ? 0 : (d.kind === 'switch' || d.kind === 'l3switch') ? 1 : 2;
    const nbrs = d => (d.ports || []).filter(p => p.peer && byId.has(p.peer.id)).map(p => p.peer.id);
    const SP = 170, Y0 = 110, DY = 170;
    let baseX = 140;
    if (this.layout.size) { let maxX = -1e9; for (const p of this.layout.values()) maxX = Math.max(maxX, p.x); baseX = maxX + 240; }
    const pos = (id) => this.layout.get(id);
    for (const t of [0, 1, 2]) {
      const group = missing.filter(d => tier(d) === t);
      if (!group.length) continue;
      // anchor = placed neighbor in a higher tier (lower number); pick the closest tier
      const items = group.map(d => {
        const ups = nbrs(d).map(id => byId.get(id)).filter(n => tier(n) < t && pos(n.id));
        ups.sort((a, b) => tier(b) - tier(a));
        const anchor = ups.length ? ups[0].id : null;
        return { d, anchor, ax: anchor !== null ? pos(anchor).x : null };
      });
      // spread siblings that share an anchor around it
      const byAnchor = new Map();
      for (const it of items) if (it.anchor !== null) { if (!byAnchor.has(it.anchor)) byAnchor.set(it.anchor, []); byAnchor.get(it.anchor).push(it); }
      for (const sibs of byAnchor.values()) { sibs.sort((a, b) => a.d.id - b.d.id); sibs.forEach((it, i) => { it.x = it.ax + (i - (sibs.length - 1) / 2) * SP; }); }
      // unanchored devices: routers connected to each other sit side by side, wider apart
      let free = baseX;
      for (const it of items.filter(i => i.anchor === null).sort((a, b) => a.d.id - b.d.id)) { it.x = free; free += t === 0 ? SP * 2 : SP; }
      // sweep left to right so nothing overlaps
      items.sort((a, b) => a.x - b.x || a.d.id - b.d.id);
      let last = -1e9;
      for (const it of items) { it.x = Math.max(it.x, last + SP * (t === 2 ? 0.75 : 1)); last = it.x; this.layout.set(it.d.id, { x: Math.round(it.x), y: Y0 + t * DY }); }
    }
  }
  setState(st) {
    this.state = st;
    this.ensureLayout(st.devices);
    const ids = new Set(st.devices.map(d => d.id));
    for (const [id, g] of this.devEls) if (!ids.has(id)) { g.remove(); this.devEls.delete(id); this.layout.delete(id); }
    for (const d of st.devices) {
      this.devInfo.set(d.id, d);
      let g = this.devEls.get(d.id);
      if (!g) {
        g = sv('g', { class: 'dev', 'data-id': d.id, role: 'button', tabindex: '-1' }, this.gDevs);
        sv('rect', { class: 'hit', x: -36, y: -36, width: 72, height: 96, rx: 8 }, g);
        const ic = sv('g', { class: 'icon' }, g); ic.innerHTML = ICONS[d.kind] || '';
        const t = sv('text', { class: 'lbl', y: 46, 'text-anchor': 'middle' }, g); g._t = t;
        this.devEls.set(d.id, g); this.placeDevice(d.id);
      }
      if (g._name !== d.name) { g._name = d.name; g._t.textContent = d.name; g.setAttribute('aria-label', d.name + ' (' + d.model + ')'); }
    }
    const keys = new Set();
    for (const l of st.links) {
      const k = linkKey(l); keys.add(k);
      let e = this.linkEls.get(k);
      if (!e) {
        const g = sv('g', { class: 'link', 'data-key': k }, this.gLinks);
        const hit = sv('line', { class: 'hit' }, g), line = sv('line', { class: 'wire' }, g);
        const da = sv('circle', { class: 'dot', r: 5 }, g), db = sv('circle', { class: 'dot', r: 5 }, g);
        const ta = sv('text', { class: 'plabel', 'text-anchor': 'middle' }, g), tb = sv('text', { class: 'plabel', 'text-anchor': 'middle' }, g);
        e = { g, hit, line, da, db, ta, tb, l, sig: '' }; this.linkEls.set(k, e); this.placeLink(e);
      }
      e.l = l;
      const ty = this.cables.get(k) || 'auto';
      if (e.ty !== ty) { e.ty = ty; e.line.setAttribute('class', 'wire ' + ty); }
      const la = this.light(l.a, l.pa), lb = this.light(l.b, l.pb), sig = la + lb + l.up;
      if (sig !== e.sig) {
        e.sig = sig; e.da.setAttribute('class', 'dot ' + la); e.db.setAttribute('class', 'dot ' + lb);
        e.ta.textContent = this.short(l.a, l.pa); e.tb.textContent = this.short(l.b, l.pb);
      }
    }
    for (const [k, e] of this.linkEls) if (!keys.has(k)) { e.g.remove(); this.linkEls.delete(k); }
  }
  port(id, name) { const d = this.devInfo.get(id); return d && d.ports.find(p => p.name === name); }
  light(id, name) { const p = this.port(id, name); return p ? p.light : 'off'; }
  short(id, name) { const p = this.port(id, name); return p ? p.short : name; }
  placeDevice(id) {
    const g = this.devEls.get(id), p = this.layout.get(id); if (!g || !p) return;
    g.setAttribute('transform', `translate(${p.x} ${p.y})`);
    for (const e of this.linkEls.values()) if (e.l.a === id || e.l.b === id) this.placeLink(e);
  }
  placeLink(e) {
    const A = this.layout.get(e.l.a), B = this.layout.get(e.l.b); if (!A || !B) return;
    const dx = B.x - A.x, dy = B.y - A.y, len = Math.hypot(dx, dy) || 1, ux = dx / len, uy = dy / len;
    // Put each status dot just outside the device's footprint (icon + name label below it), so
    // dots and port labels never sit on top of the device name.
    const exitDist = (vx, vy) => { const tx = Math.abs(vx) > 1e-6 ? 40 / Math.abs(vx) : 1e9; const ty = Math.abs(vy) > 1e-6 ? (vy > 0 ? 62 : 36) / Math.abs(vy) : 1e9; return Math.min(tx, ty) + 6; };
    const offA = Math.min(exitDist(ux, uy), len * 0.42), offB = Math.min(exitDist(-ux, -uy), len * 0.42), px = -uy * 12, py = ux * 12;
    for (const [n, v] of [['x1', A.x], ['y1', A.y], ['x2', B.x], ['y2', B.y]]) { e.line.setAttribute(n, v); e.hit.setAttribute(n, v); }
    const ax = A.x + ux * offA, ay = A.y + uy * offA, bx = B.x - ux * offB, by = B.y - uy * offB;
    e.da.setAttribute('cx', ax); e.da.setAttribute('cy', ay); e.db.setAttribute('cx', bx); e.db.setAttribute('cy', by);
    const lx = (a, b, p, s) => { a.setAttribute('x', b.x + p * s); };
    e.ta.setAttribute('x', ax + px); e.ta.setAttribute('y', ay + py + 4); e.tb.setAttribute('x', bx + px); e.tb.setAttribute('y', by + py + 4);
    // keep labels on the outside of the line: right-anchor when pushed left
    e.ta.setAttribute('text-anchor', px < -4 ? 'end' : px > 4 ? 'start' : 'middle'); e.tb.setAttribute('text-anchor', px < -4 ? 'end' : px > 4 ? 'start' : 'middle');
  }

  // ---- envelopes (simulation mode) ----
  envelope(from, to, color, ms, dropped) {
    const A = this.layout.get(from), B = this.layout.get(to); if (!A || !B) return;
    if (this.anims.length > 80) this.anims.shift().g.remove();
    const g = sv('g', { class: 'env' }, this.gEnv);
    sv('rect', { x: -8, y: -6, width: 16, height: 12, rx: 2, fill: color, stroke: 'rgba(0,0,0,.35)', 'stroke-width': 1 }, g);
    sv('path', { d: 'M-8-6 0 1 8-6', fill: 'none', stroke: 'rgba(255,255,255,.9)', 'stroke-width': 1.3 }, g);
    this.anims.push({ g, A, B, t0: performance.now(), ms, dropped });
  }
  frame(now) {
    if (!this.anims.length) return;
    this.anims = this.anims.filter(a => {
      const t = (now - a.t0) / a.ms;
      if (t >= 1) { a.g.remove(); return false; }
      const f = a.dropped ? Math.min(t, 0.5) : t;
      a.g.setAttribute('transform', `translate(${a.A.x + (a.B.x - a.A.x) * f} ${a.A.y + (a.B.y - a.A.y) * f}) scale(${1 / Math.sqrt(this.view.k) })`);
      if (a.dropped) a.g.style.opacity = t > 0.5 ? 1 - (t - 0.5) * 2 : 1;
      return true;
    });
  }
  clearAnims() { this.anims.forEach(a => a.g.remove()); this.anims = []; }
  reset() { this.devEls.forEach(g => g.remove()); this.linkEls.forEach(e => e.g.remove()); this.devEls.clear(); this.linkEls.clear(); this.devInfo.clear(); this.layout.clear(); this.cables.clear(); this.clearAnims(); }
}
