// cmdlog.js: per-device command log (like Packet Tracer's getCommandLog). Wraps the engine's console
// input so every line typed into any device is recorded with the prompt/mode it was typed at and
// whether the device answered with an error. Pure JS: no engine changes.
const MAX = 5000, MAX_LINE = 400, MAX_ERR = 240;
// "%" lines that are information rather than errors
const INFO = /^%\s*([A-Z0-9_]+-\d-[A-Z0-9_]+:|Generating|Key pair|Access VLAN does not exist|OSPF: Reference bandwidth|Please define a domain)/i;
const HOST_ERR = /^(Invalid Command|Cannot ping|Ping request could not find host|Unknown host)/i;

export function firstError(out) {
  for (const raw of String(out || '').split(/\r?\n/)) {
    const l = raw.replace(/\x1b\[[0-9;?]*[A-Za-z]/g, '').trim();
    if (!l) continue;
    if (/^%/.test(l) && !INFO.test(l)) return l.slice(0, MAX_ERR);
    if (HOST_ERR.test(l)) return l.slice(0, MAX_ERR);
  }
  return null;
}
const pad = (n) => String(n).padStart(2, '0');
export const clock = (t) => { const d = new Date(t); return pad(d.getHours()) + ':' + pad(d.getMinutes()) + ':' + pad(d.getSeconds()); };
export const stamp = (t) => { const d = new Date(t); return d.getFullYear() + '-' + pad(d.getMonth() + 1) + '-' + pad(d.getDate()) + ' ' + clock(t); };

export function createCommandLog(engine) {
  let entries = [], version = 0, source = 'user';
  const subs = new Set(), stash = new Map();
  const bump = () => { version++; subs.forEach(f => { try { f(); } catch (e) { } }); };
  const nameOf = (id) => { try { const d = engine.state().devices.find(x => x.id === id); return d ? d.name : '#' + id; } catch (e) { return '#' + id; } };

  if (engine.consoleInput && !engine.__cmdlogWrapped) {
    engine.__cmdlogWrapped = true;
    const input = engine.consoleInput.bind(engine), read = engine.consoleRead.bind(engine);
    engine.consoleInput = (id, line) => {
      let prompt = '', pw = false;
      try { prompt = engine.consolePrompt(id) || ''; pw = (engine.consoleFlags(id) & 1) !== 0; } catch (e) { }
      input(id, line);
      // Output produced right away is read here (to look for an error) and handed back to whoever
      // reads next, so terminals and the assistant see exactly what they always did.
      const o = read(id); if (o) stash.set(id, (stash.get(id) || '') + o);
      const text = String(line);
      if (!text.trim() && !pw) return;
      entries.push({ t: Date.now(), sim: engine.time ? engine.time() : 0, id, dev: nameOf(id), prompt, line: pw ? '********' : text.slice(0, MAX_LINE), src: source, err: pw ? null : firstError(o) });
      if (entries.length > MAX) entries.splice(0, entries.length - MAX);
      bump();
    };
    engine.consoleRead = (id) => { const s = stash.get(id); if (s) stash.delete(id); const r = read(id); return s ? s + r : r; };
  }

  const q = (o = {}) => {
    const dev = o.device != null && o.device !== '' ? String(o.device).toLowerCase() : null;
    let since = o.since;
    if (typeof since === 'string' && /^\d+(\.\d+)?\s*[smh]$/i.test(since.trim())) { const m = since.trim().toLowerCase(); since = Date.now() - parseFloat(m) * { s: 1e3, m: 6e4, h: 36e5 }[m.slice(-1)]; }
    else if (typeof since === 'string' && since.trim()) { since = /^\d+$/.test(since.trim()) ? +since : Date.parse(since); }
    let r = entries.filter(e => (!dev || String(e.id) === dev || e.dev.toLowerCase() === dev) && (!(since > 0) || e.t >= since) && (!o.errors_only || e.err));
    const lim = Math.max(1, +o.limit || 0);
    if (o.limit && r.length > lim) r = r.slice(-lim);
    return r;
  };
  const fmtLine = (e, withDev) => `${clock(e.t)}  ${withDev ? '[' + e.dev + '] ' : ''}${e.prompt}  ${e.line}${e.src === 'assistant' ? '  [assistant]' : e.src === 'ui' ? '  [config tab]' : ''}${e.err ? '   !! ' + e.err : ''}`;
  return {
    entries: () => entries, version: () => version, query: q,
    clear() { entries = []; stash.clear(); bump(); },
    set(arr) { entries = Array.isArray(arr) ? arr.filter(e => e && typeof e.line === 'string').slice(-MAX).map(e => ({ t: +e.t || 0, sim: +e.sim || 0, id: e.id, dev: String(e.dev || ''), prompt: String(e.prompt || ''), line: String(e.line), src: e.src === 'assistant' ? 'assistant' : e.src === 'ui' ? 'ui' : 'user', err: e.err ? String(e.err) : null })) : []; bump(); },
    withSource(s, fn) { const p = source; source = s; try { return fn(); } finally { source = p; } },
    subscribe(f) { subs.add(f); return () => subs.delete(f); },
    format(o = {}) {
      const r = q(o); const multi = !(o.device != null && o.device !== '');
      return r.length ? r.map(e => fmtLine(e, multi)).join('\n') : '(no commands logged' + (o.device ? ' for ' + o.device : '') + ')';
    },
    exportText(o = {}) {
      const r = q(o);
      return 'Uplink command log, exported ' + stamp(Date.now()) + '\n' + r.length + ' entries\n\n' + r.map(e => `${stamp(e.t)}  sim ${(e.sim / 1000).toFixed(1)}s  [${e.dev} #${e.id}]  ${e.prompt}  ${e.line}${e.src !== 'user' ? '  [' + e.src + ']' : ''}${e.err ? '   !! ' + e.err : ''}`).join('\n') + '\n';
    },
  };
}

// Renders a log view (device tab or all-devices window). deviceId null = every device.
export function buildLogView(log, deviceId, opts = {}) {
  const root = document.createElement('div'); root.className = 'cmdlog';
  const bar = document.createElement('div'); bar.className = 'cmdlog-bar';
  const err = document.createElement('label'); const cb = document.createElement('input'); cb.type = 'checkbox'; err.append(cb, ' Errors only');
  const copy = document.createElement('button'); copy.type = 'button'; copy.className = 'btn'; copy.textContent = 'Copy';
  const exp = document.createElement('button'); exp.type = 'button'; exp.className = 'btn'; exp.textContent = 'Export .txt';
  const msg = document.createElement('span'); msg.className = 'msg'; msg.setAttribute('role', 'status');
  bar.append(err, copy, exp, msg);
  const list = document.createElement('div'); list.className = 'cmdlog-list'; list.tabIndex = 0; list.setAttribute('aria-label', 'Command log');
  root.append(bar, list);
  const filt = () => ({ device: deviceId == null ? undefined : deviceId, errors_only: cb.checked });
  let ver = -1, stick = true;
  list.addEventListener('scroll', () => { stick = list.scrollTop + list.clientHeight >= list.scrollHeight - 8; });
  const render = () => {
    if (!root.isConnected) return;
    if (opts.visible && !opts.visible()) return;
    if (ver === log.version() + (cb.checked ? 0.5 : 0)) return; ver = log.version() + (cb.checked ? 0.5 : 0);
    const r = log.query(filt()), f = document.createDocumentFragment();
    if (!r.length) { const p = document.createElement('p'); p.className = 'cmdlog-empty'; p.textContent = 'Nothing logged yet. Every line typed into ' + (deviceId == null ? 'a device' : 'this device') + ' is recorded here, with the mode it was typed in.'; f.append(p); }
    for (const e of r.slice(-1500)) {
      const row = document.createElement('div'); row.className = 'cmdlog-row' + (e.err ? ' bad' : '');
      const t = document.createElement('span'); t.className = 'cl-t'; t.textContent = clock(e.t);
      const c = document.createElement('span'); c.className = 'cl-c';
      if (deviceId == null) { const d = document.createElement('b'); d.textContent = '[' + e.dev + '] '; c.append(d); }
      c.append(document.createTextNode(e.prompt + ' ' + e.line + (e.src === 'assistant' ? '   (assistant)' : e.src === 'ui' ? '   (config tab)' : '')));
      row.append(t, c);
      if (e.err) { const x = document.createElement('div'); x.className = 'cl-e'; x.textContent = e.err; row.append(x); }
      f.append(row);
    }
    list.textContent = ''; list.append(f);
    if (stick) list.scrollTop = list.scrollHeight;
  };
  let seen = false;
  const unsub = log.subscribe(() => { if (root.isConnected) seen = true; else if (seen) { unsub(); return; } requestAnimationFrame(render); });
  cb.addEventListener('change', render);
  const say = (s) => { msg.textContent = s; setTimeout(() => msg.textContent = '', 2200); };
  copy.addEventListener('click', async () => { const t = log.format(filt()); try { await navigator.clipboard.writeText(t); say('Copied'); } catch (e) { say('Copy failed'); } });
  exp.addEventListener('click', () => {
    const a = document.createElement('a'); a.href = URL.createObjectURL(new Blob([log.exportText(filt())], { type: 'text/plain' }));
    a.download = 'uplink-command-log' + (deviceId == null ? '' : '-' + (opts.name || deviceId)).replace(/[^\w.-]+/g, '_') + '.txt'; document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 2000);
  });
  render();
  return { el: root, render: () => { ver = -1; render(); }, destroy: unsub };
}
