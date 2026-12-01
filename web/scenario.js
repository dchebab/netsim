// scenario.js: graded practice scenarios. Loads a topology, shows the task sheet, and scores the network
// with the engine's grader. Configuration items update live; connectivity tests run on "Check results".
const esc = (s) => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const lsGet = (k) => { try { return localStorage.getItem(k); } catch (e) { return null; } };
const lsSet = (k, v) => { try { v == null ? localStorage.removeItem(k) : localStorage.setItem(k, v); } catch (e) { } };
const fmt = (ms) => { const s = Math.max(0, Math.round(ms / 1000)); return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0'); };

export function initScenarios({ root, engine, loadCode, toast, hasWork }) {
  const body = document.createElement('div'); body.className = 'scen-body'; root.append(body);
  root.querySelector('.soon-text')?.remove();
  let list = null, cur = null, started = 0, lastFull = null, timer = null, timer2 = null, showDetail = false;

  const persist = () => lsSet('netsim.scen', cur ? JSON.stringify({ id: cur.id, started, lastFull }) : null);
  async function loadList() {
    if (list) return list;
    const r = await fetch('scenarios/index.json', { cache: 'no-cache' }); list = (await r.json()).scenarios || []; return list;
  }
  async function fetchScenario(id) {
    const r = await fetch('scenarios/' + encodeURIComponent(id) + '.json', { cache: 'no-cache' });
    if (!r.ok) throw new Error('Scenario not found'); return r.json();
  }
  const fieldOnly = (sc) => ({ checks: sc.checks.filter(c => (c.kind || (c.from ? 'reach' : 'field')) === 'field') });
  const reachOnly = (sc) => sc.checks.filter(c => (c.kind || (c.from ? 'reach' : 'field')) === 'reach');

  function renderList() {
    stopTimer();
    body.innerHTML = '<p class="scen-intro">Each scenario gives you a network and a task sheet, with no commands. Your score updates as you configure, like a Packet Tracer activity.</p><div class="scen-list">Loading&hellip;</div>';
    loadList().then(ls => {
      body.querySelector('.scen-list').innerHTML = ls.map(s => `<button class="scen-card" data-id="${esc(s.id)}"><b>${esc(s.title)}</b><span>Modules ${esc((s.modules || []).join(', '))} &middot; ${s.time_limit_min ? esc(s.time_limit_min) + ' min' : 'untimed'}</span></button>`).join('') || '<p>No scenarios yet.</p>';
    }).catch(() => { body.querySelector('.scen-list').textContent = 'Could not load the scenario list.'; });
  }

  async function start(id, resume) {
    const sc = await fetchScenario(id);
    if (!resume) {
      if (hasWork() && !confirm('Start "' + sc.title + '"? This replaces the current network.')) return;
      await loadCode(sc.topology);
      started = Date.now(); lastFull = null;
    }
    cur = sc; persist(); renderActive(); startTimer();
  }

  function leave() { cur = null; lastFull = null; persist(); stopTimer(); renderList(); }

  function renderActive() {
    const sc = cur;
    body.innerHTML = `
      <div class="scen-top"><b class="scen-title">${esc(sc.title)}</b><span class="scen-clock" aria-label="Time"></span></div>
      <div class="scen-meter" role="group" aria-label="Score">
        <div class="scen-row"><span>Completion</span><b class="scen-pct">0%</b></div>
        <div class="scen-bar"><i></i></div>
        <div class="scen-row"><span>Connectivity tests</span><b class="scen-conn">not run</b></div>
      </div>
      <div class="scen-actions">
        <button class="btn primary" data-a="check">Check results</button>
        <button class="btn" data-a="restart">Restart</button>
        <button class="btn" data-a="leave">Leave</button>
      </div>
      <details class="scen-task" open><summary>Task</summary><p>${esc(sc.brief || '')}</p>
        <ol>${(sc.requirements || []).map(r => `<li>${esc(r)}</li>`).join('')}</ol></details>
      <details class="scen-items"><summary>Assessment items</summary>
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
    if (!cur || !engine.grade) return;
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

  function checkAll() {
    if (!cur) return;
    const r = engine.grade({ checks: cur.checks });
    if (!r || r.error) { toast('Could not grade: ' + (r && r.error || 'unknown error')); return; }
    lastFull = r; persist(); update();
    body.querySelector('.scen-items').open = true;
    toast(`Score ${r.percent}% (${r.score} of ${r.max} points)`, 'info');
  }

  function startTimer() {
    stopTimer();
    timer = setInterval(() => {
      if (!cur) return;
      const el = body.querySelector('.scen-clock'); const used = Date.now() - started;
      if (el) {
        if (cur.time_limit_min) { const left = cur.time_limit_min * 60000 - used; el.textContent = left > 0 ? fmt(left) + ' left' : 'Time up (' + fmt(-left) + ' over)'; el.classList.toggle('over', left <= 0); }
        else el.textContent = fmt(used);
      }
    }, 1000);
    // live grading of configuration items
    timer2 = setInterval(update, 2000);
  }
  function stopTimer() { clearInterval(timer); clearInterval(timer2); timer = timer2 = null; }

  body.addEventListener('click', (e) => {
    const card = e.target.closest('.scen-card'); if (card) { start(card.dataset.id).catch(err => toast(err.message)); return; }
    const a = e.target.closest('[data-a]')?.dataset.a; if (!a) return;
    if (a === 'check') checkAll();
    else if (a === 'leave') { if (confirm('Leave this scenario? Your network stays as it is.')) leave(); }
    else if (a === 'restart') { if (confirm('Restart from the original network? Your configuration will be lost.')) start(cur.id).catch(err => toast(err.message)); }
  });

  // resume an in-progress scenario (after a reload, or from a saved file); the network itself is restored by the app
  async function resume(st) {
    if (!st || !st.id) return false;
    started = st.started || Date.now(); lastFull = st.lastFull || null;
    await start(st.id, true); return true;
  }
  const saved = (() => { try { return JSON.parse(lsGet('netsim.scen') || 'null'); } catch (e) { return null; } })();
  return {
    open() { if (!cur) renderList(); else update(); },
    async startById(id) { return start(id); },
    resume,
    saved: () => saved,
    leave() { if (cur) leave(); },
    state: () => cur ? { id: cur.id, started, lastFull } : null,
    active: () => !!cur,
  };
}
