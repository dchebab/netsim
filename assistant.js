// assistant.js: lets a remote assistant drive this Uplink page over the encrypted relay (relay.js).
// Everything it does goes through the same paths as a user: lines are typed into device terminals
// (so they show up in open CLI windows), devices/cables are added through the engine.
import { createRelay, takeSetupFromHash, hasKey, hasToken, setToken, forget } from './relay.js?v=ba40f85';

export function initAssistant(ctx) {
  const { cmdlog, scen, engine, ws, getTerminal, refresh, makeCode, loadCode, toast, setBadge } = ctx;
  const checkSetup = () => { if (takeSetupFromHash()) toast('Assistant link set up on this device. Use File → Connect assistant.', 'info'); };
  checkSetup();
  addEventListener('hashchange', checkSetup); // link opened in a tab that already had the app open

  // copy console output we read so replies contain exactly what the terminal shows
  const tap = new Map();
  const read = engine.consoleRead.bind(engine);
  engine.consoleRead = (id) => { const s = read(id); if (s && tap.has(id)) tap.set(id, tap.get(id) + s); return s; };

  const byName = (n) => engine.state().devices.find(d => d.name.toLowerCase() === String(n || '').toLowerCase() || String(d.id) === String(n));
  const sleep = (ms) => new Promise(r => setTimeout(r, ms));

  function summary() {
    const st = engine.state();
    const name = (id) => st.devices.find(d => d.id === id)?.name ?? id;
    let o = '';
    for (const d of st.devices) {
      o += `${d.name} [${d.model}]`;
      if (['pc', 'laptop', 'server'].includes(d.kind)) { const h = engine.hostGet(d.id); o += ` ${h.mode} ip ${h.ip || '-'} / ${h.mask || '-'} gw ${h.gateway || '-'}${h.dhcpStatus ? ' (' + h.dhcpStatus + ')' : ''}`; }
      o += '\n';
      for (const p of d.ports) if (p.peer) o += `  ${p.short} -> ${name(p.peer.id)} ${p.peer.port} (${p.light})\n`;
    }
    return o || '(empty network)';
  }

  async function cli(dev, lines) {
    const t = getTerminal(dev.id);
    let out = '';
    tap.set(dev.id, '');
    try {
      for (const line of String(lines).split('\n')) {
        const pw = (engine.consoleFlags(dev.id) & 1) !== 0;
        out += engine.consolePrompt(dev.id) + (pw ? '' : line) + '\n';
        cmdlog.withSource('assistant', () => t.submit(line));
        out += tap.get(dev.id); tap.set(dev.id, '');
        // wait for ping / traceroute / ssh to finish, showing output as it arrives
        for (let i = 0; i < 240 && (engine.consoleFlags(dev.id) & 2); i++) {
          await sleep(250);
          const o = engine.consoleRead(dev.id); if (o) t.append(o);
          out += tap.get(dev.id); tap.set(dev.id, '');
        }
      }
      out += engine.consolePrompt(dev.id);
    } finally { tap.delete(dev.id); }
    return out;
  }

  async function handle(op, a) {
    switch (op) {
      case 'state': return { text: summary() };
      case 'cli': { const d = byName(a.device); if (!d) return { error: 'no device named ' + a.device }; return { text: await cli(d, a.lines || '') }; }
      case 'running_config': { const d = byName(a.device); if (!d) return { error: 'no device named ' + a.device }; return { text: engine.runningConfig(d.id) }; }
      case 'add_device': {
        const id = engine.addDevice(a.kind, a.name || ''); if (id < 0) return { error: engine.lastError() };
        if (a.x !== undefined && a.y !== undefined) ws.layout.set(id, { x: +a.x, y: +a.y });
        refresh(); const d = engine.state().devices.find(x => x.id === id);
        return { text: `Added ${d.name} (${d.model}) with ports: ${d.ports.map(p => p.short).join(' ')}` };
      }
      case 'remove_device': { const d = byName(a.device); if (!d) return { error: 'no device named ' + a.device }; engine.removeDevice(d.id); refresh(); return { text: 'Removed ' + d.name }; }
      case 'connect': {
        const x = byName(a.a), y = byName(a.b); if (!x || !y) return { error: 'no such device' };
        const r = engine.connect(x.id, a.a_port, y.id, a.b_port); refresh();
        return r.ok ? { text: `Connected ${x.name} ${a.a_port} <-> ${y.name} ${a.b_port}` } : { error: r.error };
      }
      case 'disconnect': { const d = byName(a.device); if (!d) return { error: 'no device named ' + a.device }; engine.disconnect(d.id, a.port); refresh(); return { text: 'Unplugged.' }; }
      case 'move': { const d = byName(a.device); if (!d) return { error: 'no device named ' + a.device }; ws.layout.set(d.id, { x: +a.x, y: +a.y }); refresh(); return { text: `${d.name} at ${a.x},${a.y}` }; }
      case 'host_ip': {
        const d = byName(a.device); if (!d) return { error: 'no device named ' + a.device };
        const r = engine.hostSet(d.id, a.dhcp ? { mode: 'dhcp' } : { mode: 'static', ip: a.ip || '', mask: a.mask || '', gateway: a.gateway || '', dns: a.dns || '' });
        refresh(); return r.ok ? { text: 'Set.' } : { error: r.error };
      }
      case 'reach': { const d = byName(a.from); if (!d) return { error: 'no device named ' + a.from }; const r = engine.reach(d.id, a.ip); return { text: `${r.replies} replies, ${r.lost} lost` }; }
      case 'export': return { text: await makeCode() };
      case 'load': await loadCode(a.code); return { text: 'Loaded.\n' + summary() };
      case 'command_log': {
        if (a.device && !byName(a.device)) { const known = cmdlog.entries().some(e => e.dev.toLowerCase() === String(a.device).toLowerCase() || String(e.id) === String(a.device)); if (!known) return { error: 'no device named ' + a.device }; }
        const d = a.device ? byName(a.device) : null;
        return { text: cmdlog.format({ device: d ? d.id : a.device, since: a.since, limit: a.limit === undefined ? 200 : a.limit, errors_only: !!a.errors_only }) };
      }
      case 'reset': engine.init(); ws.reset(); cmdlog.clear(); refresh(); return { text: 'New empty network.' };
      case 'scenario_save': {
        const r = await scen.custom.save(a.scenario);
        if (r.error) return { error: r.error };
        return { text: `${r.updated ? 'Updated' : 'Saved'} scenario "${r.sc.title}" (id ${r.id}; ${r.sc.requirements.length} requirements, ${r.sc.checks.length} checks, ${r.sc.time_limit_min || 'no'} time limit). Open it with scenario_start or #scenario=custom:${r.id}` };
      }
      case 'scenario_list': {
        const l = await scen.custom.all();
        return { text: 'My scenarios:\n' + (l.custom.map(s => `  custom:${s.id}  "${s.title}"  ${s.time_limit_min ? s.time_limit_min + ' min' : 'untimed'}, ${s.requirements} requirements, ${s.checks ? s.checks + ' checks' : 'no checks'}`).join('\n') || '  (none)') + '\nBuilt-in:\n' + (l.builtin.map(s => `  ${s.id}  "${s.title}"`).join('\n') || '  (none)') };
      }
      case 'scenario_start': {
        let id = String(a.id || ''); if (!id) return { error: 'id is required' };
        if (!id.startsWith('custom:') && scen.custom.get(id)) id = 'custom:' + id;
        try { await scen.startById(id, true); } catch (e) { return { error: e.message }; }
        return { text: 'Started ' + id + '. The workspace was replaced with its topology.\n' + summary() };
      }
      case 'scenario_delete': { const r = scen.custom.remove(a.id); return r.error ? { error: r.error } : { text: 'Deleted custom scenario ' + r.id }; }
      default: return { error: 'unknown op ' + op };
    }
  }

  const relay = createRelay((s) => {
    setBadge(s.state === 'off' ? '' : s.state === 'error' ? 'Assistant: error' : s.state === 'busy' ? 'Assistant: working' : 'Assistant: connected', s.state);
    if (s.state === 'error') toast(s.msg);
  });
  return {
    toggle() {
      if (relay.running) { relay.stop(); toast('Assistant disconnected', 'info'); return; }
      if (!hasKey()) { toast('Open your setup link on this device first.'); return; }
      if (!hasToken()) {
        const t = prompt('Paste the GitHub token for the assistant link (stored only on this device):');
        if (!t) return; setToken(t);
      }
      try { relay.start(handle); toast('Assistant connected', 'info'); } catch (e) { toast(e.message); }
    },
    forget() { relay.stop(); forget(); toast('Assistant link removed from this device', 'info'); },
  };
}
