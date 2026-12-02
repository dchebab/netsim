// windows.js: floating, draggable, resizable windows kept inside a container layer.
export class WindowManager {
  constructor(layer) {
    this.layer = layer; this.wins = new Map(); this.z = 10; this.n = 0;
    new ResizeObserver(() => this.wins.forEach(w => this.clamp(w))).observe(layer);
  }
  get(key) { return this.wins.get(key); }
  open({ key, title, content, w = Math.min(720, innerWidth - 24), h = Math.min(540, innerHeight - 120), onClose }) {
    const ex = this.wins.get(key);
    if (ex) { this.focus(ex); return ex; }
    const lw = this.layer.clientWidth, lh = this.layer.clientHeight, narrow = lw < 700;
    w = narrow ? lw - 8 : Math.min(w, lw - 16); h = Math.min(h, lh - 8);
    const el = document.createElement('div');
    el.className = 'win'; el.setAttribute('role', 'dialog'); el.setAttribute('aria-label', title);
    el.innerHTML = `<div class="win-head"><span class="win-title"></span><button class="win-x" title="Close" aria-label="Close window">&times;</button></div><div class="win-body"></div><div class="win-grip" aria-hidden="true"></div>`;
    el.querySelector('.win-title').textContent = title;
    el.querySelector('.win-body').append(content);
    const win = { key, el, x: narrow ? 4 : 60 + (this.n % 8) * 28, y: 16 + (this.n % 8) * 28, w, h, onClose,
      setTitle: (t) => { const s = el.querySelector('.win-title'); if (s.textContent !== t) s.textContent = t; } };
    this.n++;
    this.wins.set(key, win); this.layer.append(el); this.apply(win); this.focus(win);
    el.addEventListener('pointerdown', () => this.focus(win), true);
    el.querySelector('.win-x').addEventListener('click', () => this.close(key));
    this.drag(el.querySelector('.win-head'), win, 'move'); this.drag(el.querySelector('.win-grip'), win, 'size');
    return win;
  }
  focus(w) { w.el.style.zIndex = ++this.z; this.wins.forEach(o => o.el.classList.toggle('active', o === w)); }
  close(key) { const w = this.wins.get(key); if (!w) return; this.wins.delete(key); w.el.remove(); if (w.onClose) w.onClose(); }
  clamp(w) {
    const lw = this.layer.clientWidth, lh = this.layer.clientHeight;
    w.w = Math.max(Math.min(w.w, lw - 4), Math.min(300, lw - 4)); w.h = Math.max(Math.min(w.h, lh - 4), Math.min(200, lh - 4));
    w.x = Math.min(Math.max(w.x, 60 - w.w), lw - 60); w.y = Math.min(Math.max(w.y, 0), lh - 34);
    this.apply(w);
  }
  apply(w) { const s = w.el.style; s.left = w.x + 'px'; s.top = w.y + 'px'; s.width = w.w + 'px'; s.height = w.h + 'px'; }
  drag(handle, w, mode) {
    handle.addEventListener('pointerdown', (e) => {
      if (e.target.closest('button')) return;
      e.preventDefault(); handle.setPointerCapture(e.pointerId);
      const sx = e.clientX, sy = e.clientY, ox = w.x, oy = w.y, ow = w.w, oh = w.h;
      const mv = (m) => {
        if (mode === 'move') { w.x = ox + m.clientX - sx; w.y = oy + m.clientY - sy; }
        else { w.w = Math.max(300, ow + m.clientX - sx); w.h = Math.max(200, oh + m.clientY - sy); }
        this.clamp(w);
      };
      const up = () => { handle.removeEventListener('pointermove', mv); handle.removeEventListener('pointerup', up); handle.removeEventListener('pointercancel', up); };
      handle.addEventListener('pointermove', mv); handle.addEventListener('pointerup', up); handle.addEventListener('pointercancel', up);
    });
  }
}
