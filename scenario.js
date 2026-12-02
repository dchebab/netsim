// scenario.js: graded practice scenarios. Loads a topology, shows the task sheet, and scores the network
// with the engine's grader. Configuration items update live; connectivity tests run on "Check results".
const esc = (s) => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const lsGet = (k) => { try { return localStorage.getItem(k); } catch (e) { return null; } };
const lsSet = (k, v) => { try { v == null ? localStorage.removeItem(k) : localStorage.setItem(k, v); } catch (e) { } };
const fmt = (ms) => { const s = Math.max(0, Math.round(ms / 1000)); return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0'); };

// Real-time stopwatch (ignores simulation speed); pausable. elapsed = now - start - paused time.
const newWatch = () => ({ start: Date.now(), pausedAt: null, pausedTotal: 0 });
const elapsed = (w) => ((w.pausedAt ?? Date.now()) - w.start - (w.pausedTotal || 0));
const pauseWatch = (w) => { if (w.pausedAt == null) w.pausedAt = Date.now(); };
const resumeWatch = (w) => { if (w.pausedAt != null) { w.pausedTotal = (w.pausedTotal || 0) + Date.now() - w.pausedAt; w.pausedAt = null; } };

// Light text formatting for untrusted task text: everything is escaped first, then blank-line paragraphs,
// "- " / "* " bullets and "| a | b |" tables become markup. **bold** and `code` are supported inline.
const inline = (t) => esc(t).replace(/`([^`\n]+)`/g, '<code>$1</code>').replace(/\*\*([^*\n]+)\*\*/g, '<b>$1</b>');
export function fmtText(text) {
  const lines = String(text == null ? '' : text).replace(/\r\n?/g, '\n').split('\n');
  let out = '', para = [], list = [], table = [];
  const flush = () => {
    if (para.length) { out += '<p>' + para.map(inline).join('<br>') + '</p>'; para = []; }
    if (list.length) { out += '<ul>' + list.map(x => '<li>' + inline(x) + '</li>').join('') + '</ul>'; list = []; }
    if (table.length) {
      const rows = table.filter(r => !/^\|?[\s:|-]+\|?$/.test(r)).map(r => r.trim().replace(/^\||\|$/g, '').split('|').map(c => c.trim()));
      out += '<table class="scen-tbl">' + rows.map((r, i) => '<tr>' + r.map(c => (i === 0 ? '<th>' : '<td>') + inline(c) + (i === 0 ? '</th>' : '</td>')).join('') + '</tr>').join('') + '</table>'; table = [];
    }
  };
  for (const raw of lines) {
    const l = raw.replace(/\s+$/, '');
    if (!l.trim()) { flush(); continue; }
    if (/^\s*[-*] /.test(l)) { if (para.length || table.length) flush(); list.push(l.replace(/^\s*[-*] /, '')); }
    else if (/^\s*\|/.test(l)) { if (para.length || list.length) flush(); table.push(l); }
    else { if (list.length || table.length) flush(); para.push(l); }
  }
  flush(); return out;
}

// ---- custom scenarios ("My scenarios"), kept in localStorage ----
const CUSTOM_KEY = 'netsim.customScen', CP = 'custom:';
const ID_RE = /^[a-z0-9][a-z0-9_-]{0,63}$/;
const slug = (t) => String(t).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40) || 'scenario';
const customRead = () => { try { const a = JSON.parse(lsGet(CUSTOM_KEY) || '[]'); return Array.isArray(a) ? a.filter(x => x && typeof x.id === 'string' && typeof x.title === 'string') : []; } catch (e) { return []; } };
function customWrite(a) { try { localStorage.setItem(CUSTOM_KEY, JSON.stringify(a)); return true; } catch (e) { return false; } }

// Returns { sc } (cleaned copy) or { error }. Topology is optional here; the caller fills it in.
export function validateScenario(x) {
  if (!x || typeof x !== 'object' || Array.isArray(x)) return { error: 'Scenario must be a JSON object.' };
  const title = typeof x.title === 'string' ? x.title.trim() : '';
  if (!title) return { error: 'Scenario needs a "title" (string).' };
  if (title.length > 200) return { error: 'Title is too long (200 characters max).' };
  const brief = x.brief == null ? '' : x.brief;
  if (typeof brief !== 'string' || brief.length > 20000) return { error: '"brief" must be a string of at most 20000 characters.' };
  const reqs = x.requirements == null ? [] : x.requirements;
  if (!Array.isArray(reqs) || reqs.length > 100 || reqs.some(r => typeof r !== 'string' || r.length > 3000)) return { error: '"requirements" must be an array of at most 100 strings (3000 characters each).' };
  let tl = x.time_limit_min == null ? 0 : Number(x.time_limit_min);
  if (!isFinite(tl) || tl < 0 || tl > 600) return { error: '"time_limit_min" must be a number from 0 to 600 (0 or missing = untimed).' };
  const mods = x.modules == null ? [] : x.modules;
  if (!Array.isArray(mods) || mods.length > 50 || mods.some(m => typeof m !== 'number' && typeof m !== 'string')) return { error: '"modules" must be an array of module numbers.' };
  let checks = x.checks == null ? [] : x.checks;
  if (!Array.isArray(checks) || checks.length > 500) return { error: '"checks" must be an array of at most 500 checks.' };
  for (let i = 0; i < checks.length; i++) {
    const c = checks[i];
    if (!c || typeof c !== 'object' || Array.isArray(c)) return { error: `checks[${i}] must be an object.` };
    const kind = c.kind || (c.from ? 'reach' : 'field');
    if (kind === 'reach') { if (typeof c.from !== 'string' || typeof c.to !== 'string' || !c.from || !c.to) return { error: `checks[${i}] (reach) needs string "from" and "to".` }; }
    else if (kind === 'field') { if (typeof c.device !== 'string' || typeof c.field !== 'string' || !c.device || !c.field) return { error: `checks[${i}] (field) needs string "device" and "field".` }; }
    else return { error: `checks[${i}] has unknown kind "${String(kind).slice(0, 20)}" (use field or reach).` };
    if (c.points != null && (typeof c.points !== 'number' || !isFinite(c.points) || c.points < 0)) return { error: `checks[${i}].points must be a non-negative number.` };
  }
  let topology = x.topology == null ? '' : x.topology;
  if (typeof topology !== 'string') return { error: '"topology" must be an Uplink code string (ns1....).' };
  topology = topology.trim();
  if (topology) {
    const m = topology.match(/(?:#lab=|^)(ns1\.[A-Za-z0-9_-]+)/);
    if (!m) return { error: '"topology" is not an Uplink code (should start with ns1.).' };
    topology = m[1]; if (topology.length > 600000) return { error: 'Topology is too large.' };
  }
  let id = x.id == null || x.id === '' ? '' : String(x.id);
  if (id.startsWith(CP)) id = id.slice(CP.length);
  if (id && !ID_RE.test(id)) return { error: 'Invalid "id": use lowercase letters, digits, - and _ (64 characters max).' };
  return { sc: { id, title, modules: mods, time_limit_min: tl, topology, brief, requirements: reqs, checks } };
}

export function initScenarios({ showCmdLog, root, engine, loadCode, makeCode, toast, hasWork, rtRoot }) {
  const body = document.createElement('div'); body.className = 'scen-body'; root.append(body);
  root.querySelector('.soon-text')?.remove();
  let list = null, cur = null, watch = newWatch(), lastFull = null, timer2 = null, showDetail = false, exam = false, finished = false;
  // free stopwatch used when no scenario is running
  let free = (() => { try { const w = JSON.parse(lsGet('netsim.watch') || 'null'); if (w && w.start) return w; } catch (e) { } return newWatch(); })();
  const saveFree = () => lsSet('netsim.watch', JSON.stringify(free));
  const activeWatch = () => cur ? watch : free;

  const persist = () => lsSet('netsim.scen', cur ? JSON.stringify({ id: cur.id, watch, lastFull, exam, finished }) : null);
  async function loadList() {
    if (list) return list;
    const r = await fetch('scenarios/index.json', { cache: 'no-cache' }); list = (await r.json()).scenarios || []; return list;
  }
  async function fetchScenario(id) {
    if (id.startsWith(CP)) {
      const sc = customRead().find(x => x.id === id.slice(CP.length));
      if (!sc) throw new Error('Custom scenario not found');
      return { ...sc, id };
    }
    const r = await fetch('scenarios/' + encodeURIComponent(id) + '.json', { cache: 'no-cache' });
    if (!r.ok) throw new Error('Scenario not found'); return r.json();
  }
  // ----- custom scenario store -----
  const download = (name, text) => {
    const a = document.createElement('a'); a.href = URL.createObjectURL(new Blob([text], { type: 'application/json' })); a.download = name;
    document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 2000);
  };
  // opts.unique: never overwrite an existing id (import); otherwise a matching id is updated.
  async function customSave(raw, opts = {}) {
    const v = validateScenario(raw); if (v.error) return { error: v.error };
    const sc = v.sc, all = customRead();
    if (!sc.topology) {
      if (!hasWork()) return { error: 'No topology given and the workspace is empty. Build the network first or pass "topology".' };
      try { sc.topology = (await makeCode()).replace(/^#lab=/, ''); } catch (e) { return { error: 'Could not capture the workspace: ' + e.message }; }
    }
    let id = sc.id || slug(sc.title);
    if (!sc.id || opts.unique) { let base = id, n = 2; while (all.some(x => x.id === id)) id = base.slice(0, 60) + '-' + n++; }
    sc.id = id;
    const i = all.findIndex(x => x.id === id);
    if (i >= 0) all[i] = sc; else all.push(sc);
    if (all.length > 100) return { error: 'Too many custom scenarios (100 max). Delete some first.' };
    if (!customWrite(all)) return { error: 'Could not save: browser storage is full or blocked.' };
    if (!cur) renderList();
    return { id, updated: i >= 0, sc };
  }
  function customDelete(id) {
    id = String(id || '').replace(CP, '');
    const all = customRead(), i = all.findIndex(x => x.id === id);
    if (i < 0) return { error: 'No custom scenario with id ' + id };
    if (cur && cur.id === CP + id) return { error: 'That scenario is running. Leave it first.' };
    all.splice(i, 1); if (!customWrite(all)) return { error: 'Could not save: browser storage is blocked.' };
    if (!cur) renderList(); return { id };
  }
  const customSummary = (s) => ({ id: s.id, title: s.title, time_limit_min: s.time_limit_min || 0, requirements: (s.requirements || []).length, checks: (s.checks || []).length, has_topology: !!s.topology });
  async function importFile(file) {
    try {
      if (file.size > 2e6) throw new Error('File is too large.');
      const r = await customSave(JSON.parse(await file.text()), { unique: true });
      if (r.error) toast('Import failed: ' + r.error); else toast('Imported "' + r.sc.title + '"', 'info');
    } catch (e) { toast('Import failed: ' + (e instanceof SyntaxError ? 'not valid JSON' : e.message)); }
  }
  const hasChecks = (sc) => Array.isArray(sc.checks) && sc.checks.length > 0;

  const fieldOnly = (sc) => ({ checks: sc.checks.filter(c => (c.kind || (c.from ? 'reach' : 'field')) === 'field') });
  const reachOnly = (sc) => sc.checks.filter(c => (c.kind || (c.from ? 'reach' : 'field')) === 'reach');

  function renderList() {
    stopTimer();
    body.innerHTML = '<p class="scen-intro">Each scenario gives you a network and a task sheet, with no commands. Your score updates as you configure, like a Packet Tracer activity.</p><label class="scen-exam"><input type="checkbox" id="scen-exam"' + (lsGet('netsim.exam') === '1' ? ' checked' : '') + '> <span><b>Exam mode</b><br>No score or checks while you work, like the competition. Finish to see your results.</span></label><div class="scen-list">Loading&hellip;</div><div class="scen-mine"></div>';
    body.querySelector('#scen-exam').addEventListener('change', (e) => lsSet('netsim.exam', e.target.checked ? '1' : '0'));
    const mine = customRead();
    body.querySelector('.scen-mine').innerHTML = '<div class="scen-sec"><b>My scenarios</b><span class="grow"></span><button class="btn" data-a="import">Import</button><input type="file" class="scen-file" accept=".json,application/json" hidden></div>' +
      (mine.length ? mine.map(s => `<div class="scen-mycard"><button class="scen-card" data-id="${esc(CP + s.id)}"><b>${esc(s.title)}</b><span>${s.time_limit_min ? esc(s.time_limit_min) + ' min' : 'untimed'} &middot; ${hasChecks(s) ? 'auto-graded' : 'no auto-grader'}</span></button><span class="scen-mybtns"><button class="btn" data-a="export" data-id="${esc(s.id)}">Export</button><button class="btn" data-a="delete" data-id="${esc(s.id)}">Delete</button></span></div>`).join('') : '<p class="scen-intro">None yet. Import a scenario file, or ask your assistant to create one.</p>');
    body.querySelector('.scen-file').addEventListener('change', (e) => { const f = e.target.files[0]; e.target.value = ''; if (f) importFile(f); });
    loadList().then(ls => {
      body.querySelector('.scen-list').innerHTML = ls.map(s => `<button class="scen-card" data-id="${esc(s.id)}"><b>${esc(s.title)}</b><span>Modules ${esc((s.modules || []).join(', '))} &middot; ${s.time_limit_min ? esc(s.time_limit_min) + ' min' : 'untimed'}</span></button>`).join('') || '<p>No scenarios yet.</p>';
    }).catch(() => { body.querySelector('.scen-list').textContent = 'Could not load the scenario list.'; });
  }

  async function start(id, resume, force) {
    const sc = await fetchScenario(id);
    if (!resume) {
      if (!force && hasWork() && !confirm('Start "' + sc.title + '"? This replaces the current network.')) return;
      await loadCode(sc.topology);
      watch = newWatch(); lastFull = null; exam = lsGet('netsim.exam') === '1'; finished = false;
    }
    cur = sc; persist(); renderActive(); startTimer();
  }

  function leave() { cur = null; lastFull = null; persist(); stopTimer(); renderList(); }

  function renderActive() {
    const sc = cur, graded = hasChecks(sc);
    body.innerHTML = `
      <div class="scen-top"><b class="scen-title">${esc(sc.title)}</b><span class="scen-clock" aria-label="Time"></span></div>
      ${!graded ? '<p class="scen-examnote">No auto-grader for this scenario. Check your work with show commands and pings.' + (finished ? ' Finished in ' + fmt(elapsed(watch)) + '.' : '') + '</p>' : exam && !finished ? '<p class="scen-examnote">Exam mode: no score until you finish. Check your own work with show commands and pings.</p>' : ''}
      <div class="scen-meter" role="group" aria-label="Score" ${!graded || (exam && !finished) ? 'hidden' : ''}>
        <div class="scen-row"><span>Completion</span><b class="scen-pct">0%</b></div>
        <div class="scen-bar"><i></i></div>
        <div class="scen-row"><span>Connectivity tests</span><b class="scen-conn">not run</b></div>
      </div>
      <div class="scen-actions">
        ${!graded ? (finished ? '' : '<button class="btn primary" data-a="finish">Finish</button>') : exam && !finished ? '<button class="btn primary" data-a="finish">Finish</button>' : '<button class="btn primary" data-a="check">Check results</button>'}
        ${finished ? '<button class="btn" data-a="cmdlog">Show my command log</button>' : ''}
        <button class="btn" data-a="restart">Restart</button>
        <button class="btn" data-a="leave">Leave</button>
      </div>
      <details class="scen-task" open><summary>Task</summary><div class="scen-text">${fmtText(sc.brief || '')}</div>
        <ol>${(sc.requirements || []).map(r => `<li>${inline(r).replace(/\n/g, '<br>')}</li>`).join('')}</ol></details>
      <details class="scen-items" ${!graded || (exam && !finished) ? 'hidden' : ''}><summary>Assessment items</summary>
        <label class="scen-det"><input type="checkbox" ${showDetail ? 'checked' : ''}> Show current values</label>
        <ul class="scen-checks"></ul></details>`;
    body.querySelector('.scen-det input').addEventListener('change', (e) => { showDetail = e.target.checked; update(); });
    update();
  }

  function itemsHtml(items, pendingReach) {
    return items.map(it => `<li class="${it.ok ? 'ok' : 'bad'}"><span class="mk" aria-label="${it.ok ? 'correct' : 'incorrect'}">${it.ok ? '&#10003;' : '&#10007;'}</span><span class="lb">${esc(it.label || it.id)}${showDetail && it.detail ? `<small>${esc(it.detail)}</small>` : ''}</span><span class="pt">${it.points}</span></li>`).join('') +
      pendingReach.map(c => `<li class="pend"><span class="mk" aria-label="not checked">&ndash;</span><span class="lb">${esc(c.label || c.id || '')}</span><span class="pt">${c.points ?? 1}</span></li>`).join('');
  }

  function update() {
    if (!cur || !engine.grade || !hasChecks(cur) || (exam && !finished)) return;
    const live = engine.grade(fieldOnly(cur)); if (!live || live.error) return;
    const reach = reachOnly(cur);
    const reachMax = reach.reduce((a, c) => a + (c.points ?? 1), 0);
    // configuration items live; connectivity counts only from the last full check
    const conn = lastFull ? lastFull.items.filter(i => reach.some(c => c.id === i.id)) : null;
    const connScore = conn ? conn.reduce((a, i) => a + (i.ok ? i.points : 0), 0) : 0;
    const max = live.max + reachMax, score = live.score + connScore;
    const pct = max ? Math.round(score / max * 1000) / 10 : 0;
    body.querySelector('.scen-pct').textContent = pct + '%';
    body.querySelector('.scen-bar i').style.width = pct + '%';
    body.querySelector('.scen-conn').textContent = conn ? `${conn.filter(i => i.ok).length} / ${conn.length} passed` : 'not run';
    const items = live.items.concat(conn || []);
    body.querySelector('.scen-checks').innerHTML = itemsHtml(items, conn ? [] : reach);
  }

  function finish() {
    finished = true; pauseWatch(watch); persist(); renderActive(); if (hasChecks(cur)) checkAll();
  }
  function checkAll() {
    if (!cur || !hasChecks(cur)) return;
    const r = engine.grade({ checks: cur.checks });
    if (!r || r.error) { toast('Could not grade: ' + (r && r.error || 'unknown error')); return; }
    lastFull = r; persist(); update();
    body.querySelector('.scen-items').open = true;
    toast(`Score ${r.percent}% (${r.score} of ${r.max} points)`, 'info');
  }

  // clock text for the toolbar and the panel
  function clockText() {
    const w = activeWatch(), used = elapsed(w);
    if (cur && cur.time_limit_min) { const left = cur.time_limit_min * 60000 - used; return { t: left > 0 ? fmt(left) + ' left' : 'Time up, ' + fmt(-left) + ' over', over: left <= 0 }; }
    return { t: fmt(used), over: false };
  }
  // toolbar real-time clock + pause
  const rt = document.createElement('span'); rt.className = 'rt';
  rt.innerHTML = '<button class="rt-time" title="Real time (not affected by speed)"></button><button class="btn rt-pause"></button>';
  if (rtRoot) rtRoot.append(rt);
  const rtTime = rt.querySelector('.rt-time'), rtPause = rt.querySelector('.rt-pause');
  function tick() {
    const c = clockText(), w = activeWatch(), paused = w.pausedAt != null;
    rtTime.textContent = (cur ? 'Scenario ' : '') + c.t + (paused ? ' (paused)' : '');
    rtTime.classList.toggle('over', c.over); rt.classList.toggle('paused', paused);
    rtTime.title = cur ? 'Scenario time, real time (not affected by speed)' : 'Stopwatch, real time (not affected by speed). Click to reset.';
    rtPause.textContent = paused ? 'Resume' : 'Pause';
    if (cur && (exam || !hasChecks(cur)) && !finished && c.over) { finish(); toast('Time is up', 'info'); }
    const el = body.querySelector('.scen-clock');
    if (el) { el.textContent = c.t + (paused ? ' (paused)' : ''); el.classList.toggle('over', c.over); }
  }
  rtPause.addEventListener('click', () => { const w = activeWatch(); if (w.pausedAt != null) resumeWatch(w); else pauseWatch(w); cur ? persist() : saveFree(); tick(); });
  rtTime.addEventListener('click', () => { if (cur) return; if (confirm('Reset the stopwatch?')) { free = newWatch(); saveFree(); tick(); } });
  setInterval(tick, 500); saveFree(); tick();

  function startTimer() {
    stopTimer();
    // live grading of configuration items
    timer2 = setInterval(update, 2000); tick();
  }
  function stopTimer() { clearInterval(timer2); timer2 = null; }

  body.addEventListener('click', (e) => {
    const ca = e.target.closest('[data-a]')?.dataset;
    if (ca && ca.a === 'import') { body.querySelector('.scen-file')?.click(); return; }
    if (ca && ca.a === 'export') { const s = customRead().find(x => x.id === ca.id); if (s) download((s.id || 'scenario') + '.json', JSON.stringify(s, null, 2)); return; }
    if (ca && ca.a === 'delete') { const s = customRead().find(x => x.id === ca.id); if (s && confirm('Delete "' + s.title + '"? This cannot be undone.')) customDelete(s.id); return; }
    const card = e.target.closest('.scen-card'); if (card) { start(card.dataset.id).catch(err => toast(err.message)); return; }
    const a = e.target.closest('[data-a]')?.dataset.a; if (!a) return;
    if (a === 'cmdlog') { if (showCmdLog) showCmdLog(); }
    else if (a === 'check') checkAll();
    else if (a === 'finish') { if (confirm('Finish now and see your score?')) finish(); }
    else if (a === 'leave') { if (confirm('Leave this scenario? Your network stays as it is.')) leave(); }
    else if (a === 'restart') { if (confirm('Restart from the original network? Your configuration will be lost.')) start(cur.id).catch(err => toast(err.message)); }
  });

  // resume an in-progress scenario (after a reload, or from a saved file); the network itself is restored by the app
  async function resume(st) {
    if (!st || !st.id) return false;
    watch = st.watch || { start: st.started || Date.now(), pausedAt: null, pausedTotal: 0 }; lastFull = st.lastFull || null; exam = !!st.exam; finished = !!st.finished;
    await start(st.id, true); return true;
  }
  const saved = (() => { try { return JSON.parse(lsGet('netsim.scen') || 'null'); } catch (e) { return null; } })();
  return {
    open() { if (!cur) renderList(); else update(); },
    async startById(id, force) { return start(id, false, !!force); },
    custom: {
      save: customSave, remove: customDelete, summary: customSummary,
      list: () => customRead(), get: (id) => customRead().find(x => x.id === String(id || '').replace(CP, '')) || null,
      async all() { let b = []; try { b = await loadList(); } catch (e) { } return { builtin: b.map(s => ({ id: s.id, title: s.title })), custom: customRead().map(customSummary) }; },
    },
    resume,
    saved: () => saved,
    leave() { if (cur) leave(); },
    state: () => cur ? { id: cur.id, watch, lastFull, exam, finished } : null,
    active: () => !!cur,
  };
}
