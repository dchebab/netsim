# netsim: engine ↔ web contract

The engine is a Rust crate compiled to `wasm32-unknown-unknown` with **no wasm-bindgen**.
`web/netsim.wasm` exports plain C-ABI functions. Strings cross the boundary as UTF-8 in wasm
linear memory. Everything is static: no server, no network. The engine owns all network
behavior. The web layer only draws, collects input and forwards it.

## String passing

- `ns_alloc(len: u32) -> u32`: returns a pointer to `len` writable bytes. JS writes UTF-8 there.
- `ns_free(ptr: u32, len: u32)`: frees it. JS frees every pointer it allocates after the call that used it.
- Functions that return text put it in a shared result buffer and return its byte length
  (`-> u32`). Read it with `ns_result_ptr() -> u32` right after the call; it is overwritten by
  the next call. Decode it with TextDecoder.
- Each string argument is passed as two args, `(ptr, len)`.

Helper (JS):
```js
function callStr(fn, ...args) {           // args: numbers or strings
  const flat = [], frees = [];
  for (const a of args) {
    if (typeof a === 'string') {
      const b = enc.encode(a); const p = ex.ns_alloc(b.length);
      new Uint8Array(ex.memory.buffer, p, b.length).set(b);
      flat.push(p, b.length); frees.push([p, b.length]);
    } else flat.push(a);
  }
  const r = ex[fn](...flat);
  for (const [p, l] of frees) ex.ns_free(p, l);
  return r;
}
const readResult = (len) => dec.decode(new Uint8Array(ex.memory.buffer, ex.ns_result_ptr(), len));
```

## Lifecycle and time

| Export | Returns | Meaning |
|---|---|---|
| `ns_init()` | `u32` (version string len) | Must be called once. Resets to an empty network. |
| `ns_tick(ms: u32)` | `u32` | Advances simulated time by `ms` and processes due events. Returns the number of events processed. The web layer calls it from `requestAnimationFrame` with real elapsed ms (clamped to 100), times the speed multiplier. When paused (simulation mode) it does not call it. |
| `ns_time()` | `f64` | Simulated time in ms. |

## Devices and links

Kinds and models:

| kind | model | ports (canonical names) |
|---|---|---|
| `router` | 2911 | GigabitEthernet0/0, 0/1, 0/2 |
| `switch` | 2960 | FastEthernet0/1–0/24, GigabitEthernet0/1–0/2 |
| `l3switch` | 3560 | FastEthernet0/1–0/24, GigabitEthernet0/1–0/2 |
| `pc` | PC | FastEthernet0 |
| `laptop` | Laptop | FastEthernet0 |
| `server` | Server | FastEthernet0 |

| Export | Returns | Meaning |
|---|---|---|
| `ns_add_device(kind, name)` | `i32` | New device id (≥0) or -1. `name` becomes its hostname (routers/switches) or display name (hosts). Names must be unique. "" = auto name (Router0, Switch0, PC0...). |
| `ns_remove_device(id)` | `i32` | 0 ok. Also removes its links. |
| `ns_connect(a, portA, b, portB)` | `i32` | 0 ok; else error text in result buffer (call `ns_last_error()` to get len). Port names accept abbreviations (`g0/1`, `fa0/5`, `Fa0`). One cable per port. Straight-through/crossover is not modeled (auto-MDIX). |
| `ns_disconnect(id, port)` | `i32` | 0 ok. |
| `ns_last_error()` | `u32` | len of the last error message. |
| `ns_state()` | `u32` | JSON, see below. Cheap enough to call every frame. |

`ns_state()` JSON:
```json
{"time": 1234.0,
 "devices": [{"id": 0, "kind": "switch", "model": "2960", "name": "S1",
   "ports": [{"name": "FastEthernet0/1", "short": "Fa0/1",
              "link": "up|down|admin-down|err-disabled",
              "light": "green|amber|off|red",
              "peer": {"id": 3, "port": "FastEthernet0"} }]}],
 "links": [{"a": 0, "pa": "FastEthernet0/1", "b": 3, "pb": "FastEthernet0", "up": true}]}
```
Light colors follow Packet Tracer: green = forwarding, amber = up but blocking/learning (STP) or
negotiating, off/red = down. `peer` is null when unplugged.

## Consoles (CLI for routers/switches, Command Prompt for hosts)

Every device has one console. Routers/switches speak IOS; hosts speak a Windows-like prompt
(`C:\>`) with `ipconfig`, `ping`, `tracert`, `arp -a`, `ssh -l user ip`, `telnet ip`.

| Export | Returns | Meaning |
|---|---|---|
| `ns_console_input(id, line)` | `u32` | Submit one line (without newline). Output is queued; read it with `ns_console_read`. |
| `ns_console_read(id)` | `u32` | Drains all pending console output (command output and async output such as ping replies and `%LINK-3-UPDOWN` logs). Poll every frame for the open console. Lines are separated by `\n`. **It never contains prompts or the user's typed input.** The terminal always renders a live last line = `ns_console_prompt(id)` + the line being edited; on Enter it commits `prompt + line` (or `prompt` alone when the password flag is set) to scrollback, then calls `ns_console_input`, then appends whatever `ns_console_read` returns. The prompt can change after any call (re-read it every frame). Some prompts are questions, e.g. `Destination filename [startup-config]? ` or `Password: `. |
| `ns_console_prompt(id)` | `u32` | Current prompt (for example `S1(config-if)#`). |
| `ns_console_complete(id, line)` | `u32` | Tab completion: returns the completed line (unchanged if ambiguous; ambiguous also queues nothing). |
| `ns_console_help(id, line)` | `u32` | `?` help for the line typed so far (IOS rules: `sh?` lists matching words, `show ?` lists next options). Returns the help text to print; the web layer then reprints prompt + line. |
| `ns_console_flags(id)` | `u32` | Bitmask: 1 = password input (do not echo), 2 = busy (a ping/traceroute is running; Ctrl+C or Ctrl+Shift+6 sends `ns_console_break`), 4 = "--More--" paging (not used yet). |
| `ns_console_break(id)` | `u32` | Ctrl+C / Ctrl+Shift+6. |

Console behavior the web layer must implement: a terminal pane per device (several may be open),
local line editing (left/right, Home/End, Backspace, Up/Down history per device), Tab →
`ns_console_complete`, `?` keypress (not added to the line) → `ns_console_help`, Enter →
`ns_console_input`, Ctrl+C/Ctrl+Shift+6 → break, Ctrl+Z → `ns_console_input(id, "end")`.
Do not echo when flag 1 is set.

## Host settings (the "IP Configuration" window)

| Export | Returns | Meaning |
|---|---|---|
| `ns_host_get(id)` | `u32` | JSON `{"mode":"static|dhcp","ip":"","mask":"","gateway":"","dns":"","mac":"","dhcpStatus":""}` |
| `ns_host_set(id, json)` | `i32` | Same shape (mac ignored). 0 ok, else `ns_last_error`. Setting mode dhcp starts DHCP. |

## Save / load

| Export | Returns | Meaning |
|---|---|---|
| `ns_save()` | `u32` | JSON with devices (kind, model, name, running-config, startup-config, host settings) and links. The web layer wraps it with its own layout: `{"format":"netsim-1","sim":<ns_save JSON>,"layout":{"<id>":{"x":0,"y":0}}}`. |
| `ns_load(json)` | `i32` | Replaces the network. Device ids are preserved. |

## Simulation mode (packet capture)

| Export | Returns | Meaning |
|---|---|---|
| `ns_capture(on: u32)` | `u32` | 1 = record every frame transmission. |
| `ns_capture_read()` | `u32` | JSON array of events since the last read: `{"t":12.5,"from":0,"fromPort":"Gi0/1","to":2,"toPort":"Fa0/1","proto":"ICMP|ARP|STP|DTP|CDP|DHCP|SSH|TCP|UDP","summary":"…","layers":["Ethernet II: …","802.1Q: VLAN 10","IPv4: …","ICMP: Echo request"], "dropped": false, "reason": ""}`. The web layer animates an envelope along the link from→to, colored by proto, and lists events in a table where clicking a row shows `layers`. In simulation mode the web layer pauses real-time ticking and offers Play / Step (advance to the next event: `ns_step()`) / speed. |
| `ns_step()` | `u32` | Process exactly the next event (time jumps to it). Returns 1 if an event ran. |

## Grading (scenarios)

| Export | Returns | Meaning |
|---|---|---|
| `ns_running_config(id)` | `u32` | Running-config text (same as `show running-config`). |
| `ns_query(id, what)` | `u32` | JSON answers for graders. `what` ∈ `vlans`, `trunks`, `stp`, `mac`, `arp`, `routes`, `interfaces`. |
| `ns_fields(id)` | `u32` | JSON `[[name, value], ...]`: every gradable field of a device (see core/src/grade.rs). |
| `ns_grade(scenario)` | `u32` | Grades the live network against a scenario JSON (`{checks:[...]}`). Returns `{score,max,percent,items:[{id,label,points,ok,detail}]}`; empty + `ns_last_error` on bad input. |
| `ns_reach(fromId, ip)` | `u32` | Runs a ping in a cloned copy of the network (does not disturb the live one) for up to 5 s simulated: JSON `{"ok":true,"replies":4,"lost":0}`. |
