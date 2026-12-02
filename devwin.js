// devwin.js: content of a device window: Physical / Config / CLI (network gear) or Physical / Config / Desktop (hosts).
import { isHost } from './icons.js?v=ba40f85';
import { buildLogView } from './cmdlog.js?v=ba40f85';

const h = (html) => { const t = document.createElement('template'); t.innerHTML = html.trim(); return t.content.firstChild; };

// Send CLI lines through the console in the background and throw away the echo output.
function runCli(ctx, id, lines) {
  const go = () => { for (const l of lines) ctx.engine.consoleInput(id, l); ctx.engine.consoleRead(id); };
  if (ctx.cmdlog) ctx.cmdlog.withSource('ui', go); else go();
}

export function buildDeviceWindow(ctx, id) {
  const { engine } = ctx;
  const dev0 = ctx.getDevice(id);
  const host = isHost(dev0.kind);
  const root = h(`<div class="dw"><div class="tabs" role="tablist"></div><div class="panels"></div></div>`);
  const tabsEl = root.querySelector('.tabs'), panels = root.querySelector('.panels');
  const tickers = [], panelsByName = {}, tabBtns = {}, onShow = {};

  function addTab(name, el, show) {
    const b = h(`<button role="tab" class="tab" type="button"></button>`); b.textContent = name; tabsEl.append(b);
    const p = h(`<div class="panel" role="tabpanel" hidden></div>`); p.append(el); panels.append(p);
    tabBtns[name] = b; panelsByName[name] = p; onShow[name] = show;
    b.addEventListener('click', () => select(name));
  }
  function select(name) {
    for (const n in tabBtns) { const on = n === name; tabBtns[n].classList.toggle('on', on); tabBtns[n].setAttribute('aria-selected', on); panelsByName[n].hidden = !on; }
    if (onShow[name]) onShow[name]();
  }

  // ---- Physical ----
  const phys = h(`<div class="phys"><div class="chlabel"></div><div class="chassis"></div><p class="hint">Front panel. Lights show link state; hover a port for details.</p></div>`);
  const chassis = phys.querySelector('.chassis');
  phys.querySelector('.chlabel').textContent = dev0.model + (host ? '' : dev0.kind === 'router' ? ' router' : ' switch');
  const portEls = new Map();
  for (const p of dev0.ports) {
    const e = h(`<div class="pport" tabindex="0"><span class="pl"></span><span class="pn"></span></div>`);
    e.querySelector('.pn').textContent = p.short.replace(/^(Fa|Gi)/, '');
    e.dataset.kind = p.short.startsWith('Gi') ? 'gi' : 'fa';
    chassis.append(e); portEls.set(p.name, e);
  }
  chassis.classList.add(dev0.kind);
  tickers.push(() => {
    const d = ctx.getDevice(id); if (!d) return;
    for (const p of d.ports) {
      const e = portEls.get(p.name); if (!e) continue;
      const cl = 'pl ' + p.light; if (e.firstChild.className !== cl) e.firstChild.className = cl;
      const t = p.name + ' - ' + p.link + (p.peer ? ' -> ' + (ctx.getDevice(p.peer.id)?.name ?? '?') + ' ' + p.peer.port : ' (not connected)');
      if (e.title !== t) { e.title = t; e.setAttribute('aria-label', t); }
    }
  });
  addTab('Physical', phys);

  // ---- Config ----
  const cfg = h(`<div class="cfg"></div>`);
  if (host) {
    cfg.append(ipForm(ctx, id, 'Interface FastEthernet0', tickers));
  } else {
    const hn = h(`<form class="card"><h3>Global settings</h3><label>Hostname <input name="hn" autocomplete="off" spellcheck="false"></label> <button class="btn" type="submit">Set</button><span class="msg" role="status"></span></form>`);
    hn.hn.value = dev0.name;
    hn.addEventListener('submit', (e) => {
      e.preventDefault(); const n = hn.hn.value.trim(); if (!n) return;
      runCli(ctx, id, ['end', 'enable', 'configure terminal', 'hostname ' + n, 'end']);
      hn.querySelector('.msg').textContent = ' Sent.'; setTimeout(() => hn.querySelector('.msg').textContent = '', 2000); ctx.refresh();
    });
    cfg.append(hn);
    const card = h(`<div class="card"><h3>Interfaces</h3><div class="iftable"></div></div>`);
    const tbl = card.querySelector('.iftable');
    const rows = new Map();
    for (const p of dev0.ports) {
      const r = h(`<form class="ifrow"><span class="ifn"></span><label class="sw"><input type="checkbox" name="on"> On</label><span class="ifst"></span></form>`);
      r.querySelector('.ifn').textContent = p.name;
      if (dev0.kind === 'router') {
        r.append(h(`<input name="ip" placeholder="IPv4 address" aria-label="IPv4 address" autocomplete="off" spellcheck="false">`), h(`<input name="mask" placeholder="255.255.255.0" aria-label="Subnet mask" autocomplete="off" spellcheck="false">`), h(`<button class="btn" type="submit">Set</button>`));
      }
      const enter = (lines) => { runCli(ctx, id, ['end', 'enable', 'configure terminal', 'interface ' + p.name, ...lines, 'end']); ctx.refresh(); };
      r.on.addEventListener('change', () => enter([r.on.checked ? 'no shutdown' : 'shutdown']));
      r.addEventListener('submit', (e) => { e.preventDefault(); if (r.ip && r.ip.value.trim()) enter(['ip address ' + r.ip.value.trim() + ' ' + (r.mask.value.trim() || '255.255.255.0'), 'no shutdown']); });
      tbl.append(r); rows.set(p.name, r);
    }
    tickers.push(() => {
      const d = ctx.getDevice(id); if (!d) return;
      for (const p of d.ports) {
        const r = rows.get(p.name); if (!r) continue;
        const on = p.link !== 'admin-down'; if (r.on !== document.activeElement && r.on.checked !== on) r.on.checked = on;
        const st = r.querySelector('.ifst'); const cl = 'ifst ' + p.light;
        if (st.textContent !== p.link) st.textContent = p.link; if (st.className !== cl) st.className = cl;
      }
      const hnEl = hn.hn; if (document.activeElement !== hnEl && hnEl.dataset.n !== d.name) { hnEl.dataset.n = d.name; hnEl.value = d.name; }
    });
    cfg.append(card);
  }
  addTab('Config', cfg);

  // ---- CLI or Desktop ----
  if (!host) {
    const term = ctx.getTerminal(id);
    const w = h(`<div class="clipane"><div class="clihead">IOS Command Line Interface</div></div>`);
    w.append(term.root, termButtons(term));
    addTab('CLI', w, () => requestAnimationFrame(() => term.focus()));
  } else {
    const desk = h(`<div class="desk"></div>`);
    const grid = h(`<div class="apps"></div>`);
    const apps = [['IP Configuration', 'ip', true], ['Command Prompt', 'cmd', true], ['Terminal', 'term', false], ['Web Browser', 'web', false], ['Email', 'mail', false], ['Text Editor', 'txt', false]];
    const view = h(`<div class="appview" hidden><div class="apphead"><span class="at"></span><button class="btn" type="button">Back to desktop</button></div><div class="appbody"></div></div>`);
    const body = view.querySelector('.appbody');
    const open = (key, title) => {
      grid.hidden = true; view.hidden = false; view.querySelector('.at').textContent = title; body.textContent = '';
      body.classList.toggle('cmdapp', key === 'cmd');
      if (key === 'ip') body.append(ipForm(ctx, id, 'IP Configuration', tickers));
      else { const term = ctx.getTerminal(id); body.append(term.root, termButtons(term)); requestAnimationFrame(() => term.focus()); }
    };
    view.querySelector('button').addEventListener('click', () => { view.hidden = true; grid.hidden = false; body.textContent = ''; });
    for (const [t, k, ok] of apps) {
      const b = h(`<button class="app" type="button"><span class="ai"></span><span class="an"></span></button>`);
      b.querySelector('.an').textContent = t; b.querySelector('.ai').innerHTML = appGlyph(k);
      if (ok) b.addEventListener('click', () => open(k, t)); else { b.disabled = true; b.title = 'Coming soon'; b.classList.add('soon'); }
      grid.append(b);
    }
    desk.append(grid, view);
    addTab('Desktop', desk);
  }

  if (ctx.cmdlog) {
    const lv = buildLogView(ctx.cmdlog, id, { name: dev0.name, visible: () => !panelsByName['Command log'].hidden });
    addTab('Command log', lv.el, () => requestAnimationFrame(() => lv.render()));
  }

  select(host ? 'Desktop' : 'CLI');
  return { el: root, tick: () => tickers.forEach(f => f()), select };
}

function termButtons(term) {
  const bar = h(`<div class="termbtns"><button class="btn" type="button">Copy</button><button class="btn" type="button">Paste</button><span class="msg" role="status"></span></div>`);
  const [c, p] = bar.querySelectorAll('button'), msg = bar.querySelector('.msg');
  const say = (t) => { msg.textContent = t; setTimeout(() => msg.textContent = '', 2200); };
  c.addEventListener('click', async () => say((await term.copy()) ? 'Copied' : 'Copy failed'));
  p.addEventListener('click', async () => { if (!(await term.pasteFromClipboard())) say('Clipboard blocked: click the terminal and press Ctrl+V'); });
  return bar;
}

function appGlyph(k) {
  const g = {
    ip: '<svg viewBox="0 0 48 48" width="44" height="44"><rect x="6" y="8" width="36" height="26" rx="3" fill="#dfe6ee" stroke="#6b7a8c" stroke-width="2"/><rect x="10" y="12" width="28" height="18" fill="#3a8fc4"/><path d="M16 38h16" stroke="#6b7a8c" stroke-width="3"/><text x="24" y="26" font-size="11" font-weight="700" fill="#fff" text-anchor="middle" font-family="sans-serif">IP</text></svg>',
    cmd: '<svg viewBox="0 0 48 48" width="44" height="44"><rect x="5" y="8" width="38" height="32" rx="3" fill="#1b2430" stroke="#6b7a8c" stroke-width="2"/><path d="M11 17l7 5-7 5M22 29h12" fill="none" stroke="#8fe3a8" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  };
  return g[k] || '<svg viewBox="0 0 48 48" width="44" height="44"><rect x="7" y="8" width="34" height="32" rx="4" fill="none" stroke="currentColor" stroke-width="2" stroke-dasharray="4 3"/></svg>';
}

// IP configuration form (used by the Config tab and the IP Configuration app).
function ipForm(ctx, id, title, tickers) {
  const { engine } = ctx;
  const f = h(`<form class="card ipf" autocomplete="off"><h3></h3>
    <div class="radios" role="radiogroup" aria-label="Addressing mode"><label><input type="radio" name="mode" value="dhcp"> DHCP</label><label><input type="radio" name="mode" value="static"> Static</label></div>
    <label>IPv4 Address <input name="ip" inputmode="decimal" spellcheck="false"></label>
    <label>Subnet Mask <input name="mask" inputmode="decimal" spellcheck="false"></label>
    <label>Default Gateway <input name="gateway" inputmode="decimal" spellcheck="false"></label>
    <label>DNS Server <input name="dns" inputmode="decimal" spellcheck="false"></label>
    <div class="kv"><span>MAC Address</span><b class="mac"></b></div><div class="kv"><span>DHCP status</span><b class="dhcp"></b></div>
    <div class="row"><button class="btn primary" type="submit">Apply</button><span class="msg" role="status"></span></div></form>`);
  f.querySelector('h3').textContent = title;
  let dirty = false, last = 0;
  const sync = () => { const dh = f.mode.value === 'dhcp'; for (const k of ['ip', 'mask', 'gateway', 'dns']) f[k].readOnly = dh; };
  const fill = () => {
    const g = engine.hostGet(id); if (!g) return;
    f.mode.value = g.mode; for (const k of ['ip', 'mask', 'gateway', 'dns']) f[k].value = g[k] || '';
    f.querySelector('.mac').textContent = g.mac || ''; f.querySelector('.dhcp').textContent = g.dhcpStatus || '-';
    sync(); dirty = false;
  };
  f.addEventListener('input', () => { dirty = true; sync(); });
  f.addEventListener('submit', (e) => {
    e.preventDefault();
    const r = engine.hostSet(id, { mode: f.mode.value, ip: f.ip.value.trim(), mask: f.mask.value.trim(), gateway: f.gateway.value.trim(), dns: f.dns.value.trim() });
    const m = f.querySelector('.msg'); m.className = 'msg ' + (r.ok ? 'ok' : 'err'); m.textContent = r.ok ? 'Applied' : r.error;
    if (r.ok) fill(); setTimeout(() => { m.textContent = ''; }, 3000);
  });
  fill();
  tickers.push(() => {
    // refresh unless the user is mid-edit in a text box (a focused Apply button or radio must not freeze the status)
    const ae = document.activeElement, typing = f.contains(ae) && ae.tagName === 'INPUT' && ae.type !== 'radio' && !ae.readOnly;
    const n = performance.now(); if (n - last < 800 || !f.isConnected || dirty || typing) return; last = n;
    fill();
  });
  return f;
}
