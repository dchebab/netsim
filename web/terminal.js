// terminal.js: self-contained console terminal. No xterm.js.
// Model: scrollback (committed lines) + a live last line = ns_console_prompt(id) + line being edited.
const MAX_LINES = 3000;
const stripAnsi = (s) => s.replace(/\x1b\[[0-9;?]*[A-Za-z]/g, '').replace(/\r\n?/g, '\n');

export class Terminal {
  constructor(engine, id, opts = {}) {
    this.e = engine; this.id = id;
    this.partial = '';      // output text not yet terminated by a newline
    this.input = ''; this.pos = 0;
    this.prompt = ''; this.flags = 0;
    this.history = []; this.hIdx = -1; this.draft = '';
    this.queue = [];        // lines waiting to be submitted (paste); order is preserved
    this.count = 0; this.stick = true; this.dirty = true;
    this.root = el('div', 'term');
    this.scroll = el('div', 'term-scroll');
    this.lines = el('div', 'term-lines');
    this.live = el('div', 'term-line term-live');
    this.scroll.append(this.lines, this.live);
    this.ta = el('textarea', 'term-ta');
    this.ta.setAttribute('aria-label', opts.label || 'Console input');
    for (const [k, v] of [['autocapitalize', 'off'], ['autocomplete', 'off'], ['autocorrect', 'off'], ['spellcheck', 'false'], ['rows', '1']]) this.ta.setAttribute(k, v);
    this.root.append(this.scroll, this.ta);
    this.root.addEventListener('pointerup', (e) => { if (!String(getSelection()).length) this.focus(); });
    this.scroll.addEventListener('scroll', () => { this.stick = this.scroll.scrollTop + this.scroll.clientHeight >= this.scroll.scrollHeight - 6; });
    this.ta.addEventListener('keydown', (e) => this.onKey(e));
    this.ta.addEventListener('paste', (e) => { e.preventDefault(); this.paste((e.clipboardData || window.clipboardData).getData('text')); });
    this.ta.addEventListener('input', () => { const v = this.ta.value; this.ta.value = ''; if (v === '?') this.help(); else if (v) this.paste(v); });
    this.ta.addEventListener('focus', () => this.root.classList.add('focused'));
    this.ta.addEventListener('blur', () => this.root.classList.remove('focused'));
    this.refresh(true);
  }
  focus() { this.ta.focus({ preventScroll: true }); }
  shown() { return this.root.getClientRects().length > 0; }

  // ---- output ----
  commit(text, frag) {
    const d = el('div', 'term-line'); d.textContent = text; (frag || this.lines).append(d);
    if (!frag && ++this.count > MAX_LINES) { this.lines.firstChild.remove(); this.count--; }
  }
  append(text) {
    text = stripAnsi(text);
    if (!text) return;
    const parts = (this.partial + text).split('\n');
    this.partial = parts.pop();
    if (parts.length) {
      const f = document.createDocumentFragment();
      for (const p of parts) { this.commit(p, f); this.count++; }
      this.lines.append(f);
      while (this.count > MAX_LINES) { this.lines.firstChild.remove(); this.count--; }
    }
    this.dirty = true;
  }
  clear() { this.lines.textContent = ''; this.count = 0; this.partial = ''; this.dirty = true; }

  refresh(force) {
    const p = this.e.consolePrompt(this.id), f = this.e.consoleFlags(this.id);
    if (p !== this.prompt || f !== this.flags || force) { this.prompt = p; this.flags = f; this.dirty = true; }
  }
  pw() { return (this.flags & 1) !== 0; }

  // ---- per-frame poll (cheap) ----
  poll() {
    if (!this.shown()) return;
    if (this.queue.length) this.drain(40);
    const o = this.e.consoleRead(this.id);
    if (o) this.append(o);
    this.refresh();
    if (this.dirty) this.render();
    if (this.stick) this.scroll.scrollTop = this.scroll.scrollHeight;
  }
  render() {
    this.dirty = false;
    const shownInput = this.pw() ? '' : this.input;
    const pos = this.pw() ? 0 : this.pos;
    const pre = this.partial + this.prompt + shownInput.slice(0, pos);
    const cur = shownInput[pos] || ' ';
    const cursor = el('span', 'term-cursor'); cursor.textContent = cur;
    this.live.textContent = '';
    this.live.append(document.createTextNode(pre), cursor, document.createTextNode(shownInput.slice(pos + 1)));
  }

  // ---- input ----
  insert(t) { this.input = this.input.slice(0, this.pos) + t + this.input.slice(this.pos); this.pos += t.length; this.dirty = true; }
  setInput(s) { this.input = s; this.pos = s.length; this.dirty = true; }
  submit(line) {
    if (line.trim() && !this.pw() && this.history[this.history.length - 1] !== line) this.history.push(line);
    this.hIdx = -1; this.queue.push(line); this.drain(40);
  }
  drain(max) {
    for (let n = 0; this.queue.length && n < max; n++) {
      const line = this.queue.shift();
      this.refresh();
      this.commit(this.partial + this.prompt + (this.pw() ? '' : line));
      this.partial = '';
      this.e.consoleInput(this.id, line);
      const o = this.e.consoleRead(this.id); if (o) this.append(o);
    }
    this.refresh(); this.dirty = true; this.stick = true;
  }
  enter() { const l = this.input; this.input = ''; this.pos = 0; this.submit(l); }
  paste(text) {
    const parts = String(text).replace(/\r\n?/g, '\n').split('\n');
    const last = parts.pop();
    for (const p of parts) { this.insert(p); this.enter(); }
    if (last) this.insert(last);
    this.stick = true;
  }
  help() {
    this.refresh();
    const h = this.e.consoleHelp(this.id, this.input);
    this.commit(this.partial + this.prompt + this.input + '?'); this.partial = '';
    if (h) this.append(h.endsWith('\n') ? h : h + '\n');
    this.stick = true; this.dirty = true;
  }
  doBreak() {
    this.commit(this.partial + this.prompt + (this.pw() ? '' : this.input) + '^C'); this.partial = '';
    this.input = ''; this.pos = 0; this.e.consoleBreak(this.id); this.dirty = true; this.stick = true;
  }
  ctrlZ() { this.input = ''; this.pos = 0; this.queue.push('end'); this.drain(40); }

  onKey(e) {
    if (e.isComposing) return;
    const k = e.key, ctrl = e.ctrlKey, meta = e.metaKey;
    if (ctrl && e.shiftKey && (e.code === 'Digit6' || k === '^' || k === '6')) { e.preventDefault(); this.doBreak(); return; }
    if ((ctrl || meta) && k.toLowerCase() === 'c') {
      if (String(getSelection()).length || e.shiftKey || meta) return;   // let native copy happen
      e.preventDefault(); this.doBreak(); return;
    }
    if (ctrl && !e.shiftKey && k.toLowerCase() === 'z') { e.preventDefault(); this.ctrlZ(); return; }
    if (ctrl && !e.altKey) {
      const lk = k.toLowerCase();
      if (lk === 'v') return;  // native paste
      if (lk === 'a') { e.preventDefault(); this.pos = 0; this.dirty = true; return; }
      if (lk === 'e') { e.preventDefault(); this.pos = this.input.length; this.dirty = true; return; }
      if (lk === 'u') { e.preventDefault(); this.input = this.input.slice(this.pos); this.pos = 0; this.dirty = true; return; }
      if (lk === 'k') { e.preventDefault(); this.input = this.input.slice(0, this.pos); this.dirty = true; return; }
      return;
    }
    if (meta) return;
    switch (k) {
      case 'Enter': e.preventDefault(); this.enter(); return;
      case 'Backspace': e.preventDefault(); if (this.pos > 0) { this.input = this.input.slice(0, this.pos - 1) + this.input.slice(this.pos); this.pos--; this.dirty = true; } return;
      case 'Delete': e.preventDefault(); this.input = this.input.slice(0, this.pos) + this.input.slice(this.pos + 1); this.dirty = true; return;
      case 'ArrowLeft': e.preventDefault(); if (this.pos > 0) { this.pos--; this.dirty = true; } return;
      case 'ArrowRight': e.preventDefault(); if (this.pos < this.input.length) { this.pos++; this.dirty = true; } return;
      case 'Home': e.preventDefault(); this.pos = 0; this.dirty = true; return;
      case 'End': e.preventDefault(); this.pos = this.input.length; this.dirty = true; return;
      case 'ArrowUp':
        e.preventDefault();
        if (!this.history.length) return;
        if (this.hIdx === -1) { this.draft = this.input; this.hIdx = this.history.length; }
        if (this.hIdx > 0) this.hIdx--;
        this.setInput(this.history[this.hIdx]); return;
      case 'ArrowDown':
        e.preventDefault();
        if (this.hIdx === -1) return;
        this.hIdx++;
        if (this.hIdx >= this.history.length) { this.hIdx = -1; this.setInput(this.draft); } else this.setInput(this.history[this.hIdx]);
        return;
      case 'Tab': {
        e.preventDefault();
        const r = this.e.consoleComplete(this.id, this.input);
        if (typeof r === 'string' && r !== this.input) this.setInput(r);
        return;
      }
      case '?': e.preventDefault(); this.help(); return;
      case 'Escape': return;
    }
    if (k.length === 1 && !e.altKey) { e.preventDefault(); this.insert(k); this.stick = true; }
  }

  // ---- toolbar helpers ----
  copyText() {
    const sel = String(getSelection());
    if (sel) return sel;
    return [...this.lines.children].map(c => c.textContent).join('\n');
  }
  async copy() {
    const t = this.copyText();
    try { await navigator.clipboard.writeText(t); return true; } catch (e) {
      const ta = document.createElement('textarea'); ta.value = t; document.body.append(ta); ta.select();
      let ok = false; try { ok = document.execCommand('copy'); } catch (_) { } ta.remove(); return ok;
    }
  }
  async pasteFromClipboard() {
    try { this.paste(await navigator.clipboard.readText()); this.focus(); return true; } catch (e) { this.focus(); return false; }
  }
}

function el(tag, cls) { const e = document.createElement(tag); if (cls) e.className = cls; return e; }
