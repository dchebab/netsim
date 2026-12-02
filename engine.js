// engine.js: wraps the netsim wasm exports (see API.md) in a friendly JS API.
// Falls back to mock.js if netsim.wasm is missing or ?mock=1 is present.
import { createMock } from './mock.js?v=ba40f85';

const enc = new TextEncoder();
const dec = new TextDecoder();

export async function createEngine() {
  const params = new URLSearchParams(location.search);
  if (params.get('mock') === '1') return createMock();
  try {
    return await loadWasm('netsim.wasm?v=ba40f85');
  } catch (err) {
    console.warn('netsim.wasm unavailable, using mock engine:', err);
    const m = createMock();
    m.fallbackReason = String(err && err.message || err);
    return m;
  }
}

async function loadWasm(url) {
  // Tolerate unexpected imports (the engine should have none) with harmless stubs.
  const imports = new Proxy({}, { get: () => new Proxy({}, { get: () => () => 0 }) });
  let inst;
  try {
    const res = await fetch(url);
    if (!res.ok) throw new Error('HTTP ' + res.status + ' for ' + url);
    try {
      inst = (await WebAssembly.instantiateStreaming(res.clone(), imports)).instance;
    } catch (e) {
      inst = (await WebAssembly.instantiate(await res.arrayBuffer(), imports)).instance;
    }
  } catch (e) { throw e; }
  return wrap(inst.exports);
}

function wrap(ex) {
  const mem = () => new Uint8Array(ex.memory.buffer);
  const readResult = (len) => {
    if (!len) return '';
    return dec.decode(new Uint8Array(ex.memory.buffer, ex.ns_result_ptr(), len).slice());
  };
  function callStr(fn, ...args) {
    const flat = [], frees = [];
    for (const a of args) {
      if (typeof a === 'string') {
        const b = enc.encode(a);
        const p = ex.ns_alloc(b.length || 1);
        mem().set(b, p);
        flat.push(p, b.length);
        frees.push([p, b.length || 1]);
      } else flat.push(a);
    }
    let r;
    try { r = ex[fn](...flat); }
    finally { for (const [p, l] of frees) ex.ns_free(p, l); }
    return r;
  }
  const str = (fn, ...a) => readResult(callStr(fn, ...a) >>> 0);
  const json = (fn, ...a) => { const s = str(fn, ...a); try { return s ? JSON.parse(s) : null; } catch (e) { console.error(fn, 'bad json', s); return null; } };
  const lastError = () => readResult(ex.ns_last_error() >>> 0);

  const version = readResult(ex.ns_init() >>> 0);

  const api = {
    kind: 'wasm',
    version,
    tick: (ms) => ex.ns_tick(ms >>> 0),
    time: () => ex.ns_time(),
    addDevice: (kind, name = '') => callStr('ns_add_device', kind, name) | 0,
    removeDevice: (id) => callStr('ns_remove_device', id) | 0,
    connect(a, pa, b, pb) {
      const r = callStr('ns_connect', a, pa, b, pb) | 0;
      if (r === 0) return { ok: true };
      return { ok: false, error: lastError() || 'Could not connect' };
    },
    disconnect: (id, port) => callStr('ns_disconnect', id, port) | 0,
    lastError,
    state: () => json('ns_state') || { time: 0, devices: [], links: [] },
    consoleInput: (id, line) => { callStr('ns_console_input', id, line); },
    consoleRead: (id) => str('ns_console_read', id),
    consolePrompt: (id) => str('ns_console_prompt', id),
    consoleComplete: (id, line) => str('ns_console_complete', id, line),
    consoleHelp: (id, line) => str('ns_console_help', id, line),
    consoleFlags: (id) => callStr('ns_console_flags', id) >>> 0,
    consoleBreak: (id) => { callStr('ns_console_break', id); },
    hostGet: (id) => json('ns_host_get', id),
    hostSet(id, obj) {
      const r = callStr('ns_host_set', id, JSON.stringify(obj)) | 0;
      return r === 0 ? { ok: true } : { ok: false, error: lastError() || 'Invalid settings' };
    },
    save: () => json('ns_save'),
    load(sim) {
      const r = callStr('ns_load', typeof sim === 'string' ? sim : JSON.stringify(sim)) | 0;
      return r === 0 ? { ok: true } : { ok: false, error: lastError() || 'Load failed' };
    },
    init: () => { ex.ns_init(); },
    capture: (on) => { callStr('ns_capture', on ? 1 : 0); },
    captureRead: () => json('ns_capture_read') || [],
    step: () => callStr('ns_step') >>> 0,
    runningConfig: (id) => str('ns_running_config', id),
    query: (id, what) => json('ns_query', id, what),
    reach: (fromId, ip) => json('ns_reach', fromId, ip),
    exportCompact: () => str('ns_export_compact'),
    grade(sc) { const t = str('ns_grade', typeof sc === 'string' ? sc : JSON.stringify(sc)); if (!t) return { error: lastError() || 'Grading failed' }; try { return JSON.parse(t); } catch (e) { return { error: 'Bad grader output' }; } },
    fields: (id) => json('ns_fields', id),
    importCompact(txt) { const r = callStr('ns_import_compact', txt) | 0; return r === 0 ? { ok: true } : { ok: false, error: lastError() || 'Bad code' }; },
  };
  return api;
}
