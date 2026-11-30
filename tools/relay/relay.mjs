#!/usr/bin/env node
// Uplink relay: connects a local MCP client (netsim-mcp) to the Uplink web app.
// Messages travel as AES-256-GCM ciphertext in comments on one issue of a private GitHub repo.
// Every comment body is "v1." + base64url(12-byte IV | ciphertext). GitHub only ever sees ciphertext.
// Local API (127.0.0.1 only): POST /call {op, args, timeout_ms} -> waits for the browser's reply; GET /status.
// Only 'netsim' operations are relayed. Nothing is ever executed locally. Node 18+, no dependencies.
//
// Config (environment, or a JSON file whose path is in RELAY_CONFIG; env wins):
//   RELAY_REPO      owner/repo of the private repo     (config: "repo")
//   RELAY_ISSUE     issue number                       (config: "issue")
//   RELAY_KEY_FILE  file holding the 43-char key       (config: "keyFile", default ~/.config/uplink-relay/key)
//   RELAY_PORT      local port                         (config: "port", default 4380)
//   RELAY_TOKEN     GitHub token                       (config: "token"; else `gh auth token`)
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { readFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { webcrypto as wc } from 'node:crypto';

const fail = (m) => { console.error('uplink-relay: ' + m); process.exit(2); };
let cfg = {};
if (process.env.RELAY_CONFIG) {
  try { cfg = JSON.parse(readFileSync(process.env.RELAY_CONFIG, 'utf8')); } catch (e) { fail('cannot read RELAY_CONFIG: ' + e.message); }
}
const REPO = process.env.RELAY_REPO || cfg.repo;
const ISSUE = +(process.env.RELAY_ISSUE || cfg.issue || 0);
const PORT = +(process.env.RELAY_PORT || cfg.port || 4380);
const KEYFILE = process.env.RELAY_KEY_FILE || cfg.keyFile || path.join(os.homedir(), '.config', 'uplink-relay', 'key');
if (!REPO || !/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(REPO)) fail('set RELAY_REPO to owner/repo');
if (!Number.isInteger(ISSUE) || ISSUE < 1) fail('set RELAY_ISSUE to the issue number');
const POLL_MS = 1500;

const b64u = (b) => Buffer.from(b).toString('base64url');
const unb64u = (s) => new Uint8Array(Buffer.from(s, 'base64url'));
let keyText;
try { keyText = readFileSync(KEYFILE, 'utf8').trim(); } catch (e) { fail(`cannot read key file ${KEYFILE} (run tools/relay/setup.mjs first)`); }
if (unb64u(keyText).length !== 32) fail('key file must hold a 43-character base64url key (32 bytes)');
const key = await wc.subtle.importKey('raw', unb64u(keyText), 'AES-GCM', false, ['encrypt', 'decrypt']);
async function seal(obj) {
  const iv = wc.getRandomValues(new Uint8Array(12));
  const ct = new Uint8Array(await wc.subtle.encrypt({ name: 'AES-GCM', iv }, key, new TextEncoder().encode(JSON.stringify(obj))));
  const out = new Uint8Array(12 + ct.length); out.set(iv); out.set(ct, 12);
  return 'v1.' + b64u(out);
}
async function open(body) {
  if (!body || !body.startsWith('v1.')) return null;
  try { const raw = unb64u(body.slice(3)); return JSON.parse(new TextDecoder().decode(await wc.subtle.decrypt({ name: 'AES-GCM', iv: raw.slice(0, 12) }, key, raw.slice(12)))); }
  catch { return null; } // not ours / tampered
}

let token = '', tokenAt = 0;
function tok() {
  const fixed = process.env.RELAY_TOKEN || cfg.token;
  if (fixed) return fixed;
  if (!token || Date.now() - tokenAt > 30 * 60e3) {
    try { token = execFileSync('gh', ['auth', 'token'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); }
    catch { throw new Error('no GitHub token: set RELAY_TOKEN or run `gh auth login`'); }
    tokenAt = Date.now();
  }
  return token;
}
async function gh(method, p, body, extra = {}) {
  return fetch('https://api.github.com' + p, { method, signal: AbortSignal.timeout(15000), headers: { Authorization: 'Bearer ' + tok(), Accept: 'application/vnd.github+json', 'User-Agent': 'uplink-relay', ...(body ? { 'Content-Type': 'application/json' } : {}), ...extra }, body: body ? JSON.stringify(body) : undefined });
}
const log = (...a) => console.log(new Date().toISOString(), ...a);

const pending = new Map(); // id -> {resolve, timer}
const seen = new Set();
let etag = '', since = new Date(Date.now() - 60e3).toISOString(), browserSeen = 0, lastPoll = Date.now();

async function post(obj) {
  const r = await gh('POST', `/repos/${REPO}/issues/${ISSUE}/comments`, { body: await seal({ from: 'server', ts: Date.now(), ...obj }) });
  if (!r.ok) throw new Error('post failed ' + r.status);
}
// Only replies to our own pending calls are accepted; every other message type is ignored.
function handle(msg) {
  if (msg.from !== 'browser' || Date.now() - (msg.ts || 0) > 10 * 60e3) return;
  browserSeen = Date.now();
  if (msg.type === 'reply' && pending.has(msg.re)) { const p = pending.get(msg.re); pending.delete(msg.re); clearTimeout(p.timer); p.resolve(msg.data); }
}
async function pollOnce() {
  const r = await gh('GET', `/repos/${REPO}/issues/${ISSUE}/comments?since=${encodeURIComponent(since)}&per_page=100`, null, etag ? { 'If-None-Match': etag } : {});
  if (r.status === 304) return;
  if (!r.ok) throw new Error('GitHub returned ' + r.status + (r.status === 401 || r.status === 403 || r.status === 404 ? ' (check the token, repo name and Issues permission)' : ''));
  etag = r.headers.get('etag') || '';
  for (const c of await r.json()) {
    if (seen.has(c.id)) continue;
    seen.add(c.id);
    const msg = await open(c.body);
    if (msg) handle(msg);
  }
}
// delete comments older than 3 minutes so the channel stays small
async function cleanup() {
  const r = await gh('GET', `/repos/${REPO}/issues/${ISSUE}/comments?per_page=100`);
  if (!r.ok) return;
  for (const c of await r.json()) if (Date.now() - Date.parse(c.created_at) > 3 * 60e3) await gh('DELETE', `/repos/${REPO}/issues/comments/${c.id}`);
}
let lastErr = '';
async function loop() {
  for (;;) {
    try { await pollOnce(); lastPoll = Date.now(); lastErr = ''; }
    catch (e) { if (e.message !== lastErr) log('poll error:', e.message); lastErr = e.message; lastPoll = Date.now(); }
    await new Promise(r => setTimeout(r, lastErr ? 5000 : POLL_MS));
  }
}
setInterval(() => cleanup().catch(() => {}), 60e3);
setInterval(() => { if (seen.size > 5000) seen.clear(); }, 600e3);
// watchdog: if the poll loop itself hangs for 60 s, exit so a supervisor (systemd) can restart us.
// Ordinary poll errors (bad token, offline) do not trip it; the loop keeps retrying.
setInterval(() => { if (Date.now() - lastPoll > 60e3) { log('poll stalled, exiting'); process.exit(1); } }, 15e3);

http.createServer((req, res) => {
  const send = (code, obj) => { res.writeHead(code, { 'Content-Type': 'application/json' }); res.end(JSON.stringify(obj)); };
  if (req.method === 'GET' && req.url === '/status') return send(200, { browserSeenAgo: browserSeen ? Math.round((Date.now() - browserSeen) / 1000) : null, pending: pending.size, lastPollAgo: Math.round((Date.now() - lastPoll) / 1000), lastError: lastErr || null });
  if (req.method !== 'POST' || req.url !== '/call') return send(404, { error: 'not found' });
  // JSON only: browsers must preflight this, and we never answer preflights, so web pages cannot call us.
  if (!/^application\/json\b/i.test(req.headers['content-type'] || '')) return send(415, { error: 'Content-Type must be application/json' });
  let body = '';
  req.on('data', d => { body += d; if (body.length > 1e6) req.destroy(); });
  req.on('end', async () => {
    let j; try { j = JSON.parse(body); } catch { return send(400, { error: 'bad json' }); }
    if (typeof j.op !== 'string') return send(400, { error: 'op required' });
    const id = b64u(wc.getRandomValues(new Uint8Array(9)));
    const timeout = Math.min(+(j.timeout_ms || 30000), 180000);
    const result = new Promise(resolve => { const timer = setTimeout(() => { pending.delete(id); resolve({ error: 'timeout: the browser did not answer (is Uplink open with the assistant connected?)' }); }, timeout); pending.set(id, { resolve, timer }); });
    try { await post({ type: 'netsim', id, data: { op: j.op, args: j.args || {} } }); } catch (e) { pending.delete(id); return send(502, { error: e.message }); }
    send(200, await result);
  });
}).listen(PORT, '127.0.0.1', () => log(`uplink relay listening on 127.0.0.1:${PORT} (repo ${REPO}, issue #${ISSUE})`));
loop();
