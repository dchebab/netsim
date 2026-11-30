// mock.js: a small fake engine with the same JS API as engine.js, for UI testing only.
const rng = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
const MODELS = {
  router: { model: '2911', ports: ['GigabitEthernet0/0', 'GigabitEthernet0/1', 'GigabitEthernet0/2'] },
  switch: { model: '2960', ports: [...rng(1, 24).map(n => 'FastEthernet0/' + n), 'GigabitEthernet0/1', 'GigabitEthernet0/2'] },
  l3switch: { model: '3560', ports: [...rng(1, 24).map(n => 'FastEthernet0/' + n), 'GigabitEthernet0/1', 'GigabitEthernet0/2'] },
  pc: { model: 'PC', ports: ['FastEthernet0'] },
  laptop: { model: 'Laptop', ports: ['FastEthernet0'] },
  server: { model: 'Server', ports: ['FastEthernet0'] },
};
const BASE = { router: 'Router', switch: 'Switch', l3switch: 'Switch', pc: 'PC', laptop: 'Laptop', server: 'Server' };
const short = (p) => p.replace('GigabitEthernet', 'Gi').replace('FastEthernet', 'Fa');
const isHost = (k) => k === 'pc' || k === 'laptop' || k === 'server';
const is = (w, full, min = 1) => !!w && w.length >= min && full.startsWith(w.toLowerCase());

export function createMock() {
  let devices, links, nextId, time, pending, captured, capturing, timers;
  function reset() { devices = new Map(); links = []; nextId = 0; time = 0; pending = []; captured = []; capturing = false; timers = []; }
  reset();

  const resolvePort = (d, name) => {
    const m = /^([a-z]+)\s*(\d.*)$/i.exec(String(name).trim());
    if (!m) return null;
    const t = m[1].toLowerCase(), rest = m[2];
    return d.ports.find(p => { const pl = p.toLowerCase(); const ty = pl.startsWith('gig') ? 'g' : 'f'; return (t[0] === ty) && pl.endsWith(rest.toLowerCase()) && pl.replace(/^[a-z]+/, '') === rest; }) || null;
  };
  const linkOf = (id, port) => links.find(l => (l.a === id && l.pa === port) || (l.b === id && l.pb === port));
  const neighbors = (id) => links.filter(l => l.a === id || l.b === id).map(l => (l.a === id ? l.b : l.a));
  const nameOf = (id) => devices.get(id)?.name ?? '?';

  function emit(from, to, proto, summary, delay = 0) {
    const l = links.find(l => (l.a === from && l.b === to) || (l.a === to && l.b === from));
    if (!l) return;
    const fp = l.a === from ? l.pa : l.pb, tp = l.a === from ? l.pb : l.pa;
    pending.push({ t: time + delay, from, fromPort: short(fp), to, toPort: short(tp), proto, summary,
      layers: ['Ethernet II: ' + nameOf(from) + ' -> ' + nameOf(to), proto + ': ' + summary], dropped: false, reason: '' });
    pending.sort((a, b) => a.t - b.t);
  }
  function addTimer(at, fn) { timers.push({ at, fn }); timers.sort((a, b) => a.at - b.at); }

  const prompt = (d) => {
    if (d.ask) return d.ask.q;
    if (isHost(d.kind)) return d.app === 'ssh' ? 'Password: ' : 'C:\\>';
    return d.name + ({ user: '>', priv: '#', config: '(config)#', if: '(config-if)#' })[d.mode];
  };
  const out = (d, s) => { d.out += s + '\n'; };

  function hostCmd(d, line) {
    const w = line.trim().split(/\s+/), c = (w[0] || '').toLowerCase();
    if (!c) return;
    if (c === 'ipconfig') { const h = d.host; out(d, 'FastEthernet0 Connection:\n   IPv4 Address......: ' + (h.ip || '0.0.0.0') + '\n   Subnet Mask.......: ' + (h.mask || '0.0.0.0') + '\n   Default Gateway...: ' + (h.gateway || '0.0.0.0')); }
    else if (c === 'ping' && w[1]) {
      out(d, '\nPinging ' + w[1] + ' with 32 bytes of data:\n'); d.busy = true;
      const nb = neighbors(d.id);
      for (let i = 0; i < 4; i++) {
        addTimer(time + 300 + i * 500, () => { out(d, nb.length ? 'Reply from ' + w[1] + ': bytes=32 time<1ms TTL=128' : 'Request timed out.'); });
        nb.forEach(n => { emit(d.id, n, 'ICMP', 'Echo request', 300 + i * 500); emit(n, d.id, 'ICMP', 'Echo reply', 330 + i * 500); });
      }
      addTimer(time + 2400, () => { out(d, '\nPing statistics for ' + w[1] + ': Sent = 4'); d.busy = false; });
    } else out(d, 'Invalid command.');
  }
  const WORDS = {
    user: [['enable', 'Turn on privileged commands'], ['ping', 'Send echo messages'], ['show', 'Show running system information'], ['exit', 'Exit from the EXEC']],
    priv: [['configure', 'Enter configuration mode'], ['copy', 'Copy from one file to another'], ['disable', 'Turn off privileged commands'], ['ping', 'Send echo messages'], ['show', 'Show running system information']],
    config: [['hostname', 'Set system hostname'], ['interface', 'Select an interface to configure'], ['exit', 'Exit from configure mode'], ['end', 'Exit to privileged EXEC']],
    if: [['ip', 'Interface IP configuration'], ['shutdown', 'Shutdown the selected interface'], ['no', 'Negate a command'], ['exit', 'Exit from interface mode'], ['end', 'Exit to privileged EXEC']],
  };
  function ios(d, line) {
    if (d.ask) { const a = d.ask; d.ask = null; a.done(line); return; }
    const w = line.trim().split(/\s+/); const c = w[0];
    if (!c) return;
    const bad = () => out(d, '% Invalid input detected at \'^\' marker.');
    if (is(c, 'exit', 2)) { d.mode = d.mode === 'if' ? 'config' : d.mode === 'config' ? 'priv' : 'user'; return; }
    if (is(c, 'end', 3) || c === '\u001a') { if (d.mode !== 'user') d.mode = 'priv'; return; }
    if (d.mode === 'user') {
      if (is(c, 'enable', 2)) d.mode = 'priv';
      else if (is(c, 'ping', 2) && w[1]) hostCmd(d, line); else if (is(c, 'show', 2)) out(d, d.name + ' mock IOS, version 0.0'); else bad();
    } else if (d.mode === 'priv') {
      if (is(c, 'disable', 3)) d.mode = 'user';
      else if (is(c, 'configure', 4)) { d.mode = 'config'; out(d, 'Enter configuration commands, one per line.  End with CNTL/Z.'); }
      else if (is(c, 'ping', 2) && w[1]) hostCmd(d, line);
      else if (is(c, 'copy', 3)) d.ask = { q: 'Destination filename [startup-config]? ', done: () => out(d, 'Building configuration...\n[OK]') };
      else if (is(c, 'show', 2)) { if (/^ip/.test(w[1] || '')) { out(d, 'Interface              IP-Address      Status'); d.ports.forEach(p => out(d, (short(p) + '                ').slice(0, 22) + 'unassigned      ' + (linkOf(d.id, p) ? 'up' : 'down'))); } else out(d, 'Building configuration...\nhostname ' + d.name); }
      else bad();
    } else if (d.mode === 'config') {
      if (is(c, 'hostname', 2) && w[1]) d.name = w[1];
      else if (is(c, 'interface', 1) && w[1]) { const p = resolvePort(d, w.slice(1).join('')); if (p) { d.mode = 'if'; d.cur = p; } else bad(); }
      else bad();
    } else {
      if (is(c, 'shutdown', 2)) d.shut.add(d.cur); else if (c === 'no' && is(w[1], 'shutdown', 2)) d.shut.delete(d.cur);
      else if (is(c, 'ip', 2)) { } else bad();
    }
  }
  function lineHelp(d, line) {
    if (isHost(d.kind)) return 'ipconfig\nping\n';
    const words = WORDS[d.mode]; const t = line.trim();
    if (t === '' || line.endsWith(' ')) return t === '' ? words.map(([a, b]) => '  ' + (a + '            ').slice(0, 14) + b).join('\n') : '  <cr>';
    return words.filter(([a]) => a.startsWith(t.toLowerCase())).map(([a]) => a).join('  ');
  }

  const api = {
    kind: 'mock',
    version: 'mock-0',
    init: reset,
    tick(ms) {
      time += ms; let n = 0;
      while (pending.length && pending[0].t <= time) { const e = pending.shift(); if (capturing) captured.push(e); n++; }
      while (timers.length && timers[0].at <= time) timers.shift().fn();
      return n;
    },
    time: () => time,
    addDevice(kind, name = '') {
      const m = MODELS[kind]; if (!m) { api._err = 'Unknown kind'; return -1; }
      if (!name) { let i = 0; const used = new Set([...devices.values()].map(d => d.name)); while (used.has(BASE[kind] + i)) i++; name = BASE[kind] + i; }
      else if ([...devices.values()].some(d => d.name === name)) { api._err = 'Name in use'; return -1; }
      const id = nextId++;
      devices.set(id, { id, kind, model: m.model, name, ports: m.ports, mode: 'user', out: '', busy: false, shut: new Set(), ask: null,
        host: isHost(kind) ? { mode: 'static', ip: '', mask: '', gateway: '', dns: '', mac: '00:0A:41:' + (id + 16).toString(16).toUpperCase().padStart(2, '0') + ':00:01', dhcpStatus: '' } : null });
      return id;
    },
    removeDevice(id) { if (!devices.delete(id)) return -1; links = links.filter(l => l.a !== id && l.b !== id); return 0; },
    connect(a, pa, b, pb) {
      const A = devices.get(a), B = devices.get(b);
      if (!A || !B) return { ok: false, error: 'No such device' };
      if (a === b) return { ok: false, error: 'Cannot connect a device to itself' };
      const ra = resolvePort(A, pa), rb = resolvePort(B, pb);
      if (!ra) return { ok: false, error: 'No such port: ' + pa }; if (!rb) return { ok: false, error: 'No such port: ' + pb };
      if (linkOf(a, ra) || linkOf(b, rb)) return { ok: false, error: 'Port already in use' };
      links.push({ a, pa: ra, b, pb: rb });
      if (!isHost(A.kind) && !isHost(B.kind)) { emit(a, b, 'CDP', 'Device ID ' + A.name, 100); emit(b, a, 'STP', 'Root bridge hello', 200); }
      return { ok: true };
    },
    disconnect(id, port) { const d = devices.get(id); const p = d && resolvePort(d, port) || port; const n = links.length; links = links.filter(l => !((l.a === id && l.pa === p) || (l.b === id && l.pb === p))); return n === links.length ? -1 : 0; },
    lastError: () => api._err || '',
    state() {
      return { time, devices: [...devices.values()].map(d => ({ id: d.id, kind: d.kind, model: d.model, name: d.name,
        ports: d.ports.map(p => { const l = linkOf(d.id, p); const down = d.shut.has(p);
          return { name: p, short: short(p), link: down ? 'admin-down' : l ? 'up' : 'down', light: down ? 'red' : l ? (isHost(d.kind) ? 'green' : (time % 4000 < 2000 && l ? 'green' : 'amber')) : 'off',
            peer: l ? { id: l.a === d.id ? l.b : l.a, port: l.a === d.id ? l.pb : l.pa } : null }; }) })),
        links: links.map(l => ({ a: l.a, pa: l.pa, b: l.b, pb: l.pb, up: true })) };
    },
    consoleInput(id, line) { const d = devices.get(id); if (!d) return; if (isHost(d.kind)) hostCmd(d, line); else ios(d, line); },
    consoleRead(id) { const d = devices.get(id); if (!d) return ''; const o = d.out; d.out = ''; return o; },
    consolePrompt: (id) => { const d = devices.get(id); return d ? prompt(d) : ''; },
    consoleComplete(id, line) { const d = devices.get(id); if (!d || isHost(d.kind)) return line; const m = WORDS[d.mode].filter(([a]) => a.startsWith(line.toLowerCase())); return line && m.length === 1 ? m[0][0] + ' ' : line; },
    consoleHelp: (id, line) => { const d = devices.get(id); return d ? lineHelp(d, line) : ''; },
    consoleFlags: (id) => { const d = devices.get(id); return d && d.busy ? 2 : 0; },
    consoleBreak(id) { const d = devices.get(id); if (d && d.busy) { d.busy = false; timers = []; out(d, '\nControl-C'); } },
    hostGet(id) { const d = devices.get(id); return d && d.host ? { ...d.host } : null; },
    hostSet(id, o) {
      const d = devices.get(id); if (!d || !d.host) return { ok: false, error: 'Not a host' };
      const bad = ['ip', 'mask', 'gateway', 'dns'].find(k => o[k] && !/^\d{1,3}(\.\d{1,3}){3}$/.test(o[k]));
      if (bad && o.mode !== 'dhcp') return { ok: false, error: 'Invalid ' + bad + ' address' };
      Object.assign(d.host, { mode: o.mode, ip: o.ip || '', mask: o.mask || '', gateway: o.gateway || '', dns: o.dns || '' });
      if (o.mode === 'dhcp') Object.assign(d.host, { ip: '192.168.1.' + (10 + id), mask: '255.255.255.0', gateway: '192.168.1.1', dhcpStatus: 'Bound' }); else d.host.dhcpStatus = '';
      return { ok: true };
    },
    save() { return { nextId, devices: [...devices.values()].map(d => ({ id: d.id, kind: d.kind, model: d.model, name: d.name, host: d.host })), links: links.map(l => ({ ...l })) }; },
    load(sim) {
      try {
        const s = typeof sim === 'string' ? JSON.parse(sim) : sim; reset(); nextId = s.nextId || 0;
        for (const x of s.devices) { devices.set(x.id, { ...x, ports: MODELS[x.kind].ports, mode: 'user', out: '', busy: false, shut: new Set(), ask: null }); nextId = Math.max(nextId, x.id + 1); }
        links = s.links || []; return { ok: true };
      } catch (e) { reset(); return { ok: false, error: 'Bad file' }; }
    },
    capture(on) { capturing = !!on; },
    captureRead() { const c = captured; captured = []; return c; },
    step() { const e = pending.shift(); if (!e) return 0; time = Math.max(time, e.t); if (capturing) captured.push(e); while (timers.length && timers[0].at <= time) timers.shift().fn(); return 1; },
    runningConfig: (id) => 'hostname ' + nameOf(id),
    query: () => ({}),
    reach: () => ({ ok: true, replies: 4, lost: 0 }),
  };
  return api;
}
