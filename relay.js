// relay.js: optional encrypted link to a remote assistant through comments on one issue of a private
// GitHub repo that you own. Setup: open the app once with #setup=<key>~<owner/repo>~<issue>
// (stored on this device only), then paste a fine-grained GitHub token limited to that repo's issues.
// Messages are AES-256-GCM encrypted with the key; GitHub only stores ciphertext.
const POLL_MS = 1500;
const cfg = () => { const r = (ls.get('netsim.relay.repo') || '').split('~'); return { repo: r[0], issue: +r[1] || 1 }; };
const ls = { get: (k) => { try { return localStorage.getItem(k); } catch { return null; } }, set: (k, v) => { try { localStorage.setItem(k, v); } catch { } }, del: (k) => { try { localStorage.removeItem(k); } catch { } } };
const b64u = (b) => { let s = ''; for (const x of b) s += String.fromCharCode(x); return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, ''); };
const unb64u = (s) => { s = s.replace(/-/g, '+').replace(/_/g, '/'); while (s.length % 4) s += '='; return Uint8Array.from(atob(s), c => c.charCodeAt(0)); };

export function takeSetupFromHash() {
  let h = location.hash; try { h = decodeURIComponent(h); } catch { }
  const m = h.trim().match(/^#setup=([A-Za-z0-9_-]{40,})~([A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+)~(\d+)\/?$/);
  if (!m) return false;
  ls.set('netsim.relay.key', m[1]);
  ls.set('netsim.relay.repo', m[2] + '~' + m[3]);
  history.replaceState(null, '', location.pathname + location.search);
  return true;
}
export const hasKey = () => !!ls.get('netsim.relay.key');
export const hasToken = () => !!ls.get('netsim.relay.token');
export const setToken = (t) => ls.set('netsim.relay.token', t.trim());
export const forget = () => { ls.del('netsim.relay.key'); ls.del('netsim.relay.token'); ls.del('netsim.relay.repo'); };
export const relayRepo = () => cfg().repo;

export function createRelay(onStatus) {
  let key = null, running = false, etag = '', since = '', seen = new Set(), handler = null, waiters = new Map();
  const status = (s) => onStatus && onStatus(s);
  async function getKey() { if (!key) key = await crypto.subtle.importKey('raw', unb64u(ls.get('netsim.relay.key')), 'AES-GCM', false, ['encrypt', 'decrypt']); return key; }
  async function seal(obj) { const iv = crypto.getRandomValues(new Uint8Array(12)); const ct = new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, await getKey(), new TextEncoder().encode(JSON.stringify(obj)))); const o = new Uint8Array(12 + ct.length); o.set(iv); o.set(ct, 12); return 'v1.' + b64u(o); }
  async function open(body) { if (!body || !body.startsWith('v1.')) return null; try { const raw = unb64u(body.slice(3)); return JSON.parse(new TextDecoder().decode(await crypto.subtle.decrypt({ name: 'AES-GCM', iv: raw.slice(0, 12) }, await getKey(), raw.slice(12)))); } catch { return null; } }
  async function gh(method, path, body, extra = {}) {
    return fetch('https://api.github.com' + path, { method, cache: 'no-store', headers: { Authorization: 'Bearer ' + ls.get('netsim.relay.token'), Accept: 'application/vnd.github+json', ...(body ? { 'Content-Type': 'application/json' } : {}), ...extra }, body: body ? JSON.stringify(body) : undefined });
  }
  async function send(obj) {
    const r = await gh('POST', `/repos/${cfg().repo}/issues/${cfg().issue}/comments`, { body: await seal({ from: 'browser', ts: Date.now(), ...obj }) });
    if (r.status === 401 || r.status === 403 || r.status === 404) throw new Error('GitHub rejected the token (' + r.status + ')');
    if (!r.ok) throw new Error('send failed ' + r.status);
  }
  async function pollOnce() {
    const r = await gh('GET', `/repos/${cfg().repo}/issues/${cfg().issue}/comments?since=${encodeURIComponent(since)}&per_page=100`, null, etag ? { 'If-None-Match': etag } : {});
    if (r.status === 304) return;
    if (r.status === 401 || r.status === 403 || r.status === 404) { status({ state: 'error', msg: 'GitHub rejected the token (' + r.status + ')' }); running = false; return; }
    if (!r.ok) { status({ state: 'warn', msg: 'GitHub ' + r.status }); return; }
    etag = r.headers.get('etag') || '';
    for (const c of await r.json()) {
      if (seen.has(c.id)) continue; seen.add(c.id);
      const m = await open(c.body);
      if (!m || m.from !== 'server' || Date.now() - (m.ts || 0) > 10 * 60e3) continue;
      if (m.re && waiters.has(m.re)) { waiters.get(m.re)(m); continue; }
      if (m.type === 'netsim' && handler) {
        status({ state: 'busy', msg: m.data?.op });
        let data; try { data = await handler(m.data?.op, m.data?.args || {}); } catch (e) { data = { error: String(e && e.message || e) }; }
        try { await send({ type: 'reply', re: m.id, data }); } catch (e) { status({ state: 'warn', msg: e.message }); }
        status({ state: 'on' });
      }
    }
  }
  async function loop() { while (running) { try { await pollOnce(); } catch (e) { status({ state: 'warn', msg: e.message }); } await new Promise(r => setTimeout(r, POLL_MS)); } }
  return {
    get running() { return running; },
    start(h) { if (running) return; if (!hasKey() || !hasToken()) throw new Error('Not set up'); handler = h; running = true; etag = ''; since = new Date(Date.now() - 30e3).toISOString(); status({ state: 'on' }); loop(); send({ type: 'hello' }).catch(e => status({ state: 'error', msg: e.message })); },
    stop() { running = false; status({ state: 'off' }); },
    // one-shot request that does not need the live link: send, then poll for the answer
    async request(type, data, waitMs = 60000) {
      const id = b64u(crypto.getRandomValues(new Uint8Array(9)));
      const got = []; const done = new Promise(res => waiters.set(id, (m) => { got.push(m); if (m.type.endsWith('.done')) res(); }));
      if (!since) since = new Date(Date.now() - 30e3).toISOString();
      await send({ type, id, data });
      const t0 = Date.now();
      while (Date.now() - t0 < waitMs) { if (!running) { try { await pollOnce(); } catch { } } if (got.some(m => m.type.endsWith('.done'))) break; await new Promise(r => setTimeout(r, POLL_MS)); }
      waiters.delete(id); return got;
    },
  };
}
