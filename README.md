# Uplink

A network simulator that runs entirely in the browser. Build topologies with routers, switches and PCs, cable them together, and configure them from an IOS-style command line. Every `show` command reads the live state of a simulated network, so what you configure is what actually happens on the wire.

The whole app is static files (HTML, JavaScript and one WebAssembly module), so it can be hosted anywhere, including GitHub Pages.

## What it simulates

- **Layer 2:** Ethernet switching with MAC learning and aging, VLANs, 802.1Q trunks, native VLANs, allowed-VLAN lists, DTP (access / trunk / dynamic auto / dynamic desirable / nonegotiate), port security (maximum, sticky, violation modes, err-disable), CDP neighbors.
- **Spanning tree:** PVST+ and Rapid PVST+ per VLAN, root election by priority and MAC, port roles and states with real timers, PortFast and BPDU Guard.
- **Layer 3:** IPv4, ARP (including proxy ARP), ICMP, static and default routes, router-on-a-stick sub-interfaces, SVIs and inter-VLAN routing on the multilayer switch, OSPF, standard and extended ACLs, DHCP server and relay, NAT and PAT.
- **Management:** hostname, enable secret and password, line passwords, local users, SSH and Telnet between devices, banners, `service password-encryption`, `copy running-config startup-config`, `reload`.
- **PCs:** IP configuration (static or DHCP) and a command prompt with `ipconfig`, `ping`, `tracert`, `arp`, `ssh` and `telnet`.

The CLI supports abbreviations (`sh ip int br`), Tab completion, `?` help, `do`, `no`, interface ranges, and IOS-style error messages.

## Running it

```
./build.sh                      # builds core/ to web/netsim.wasm
cd web && python3 -m http.server 8080
```

Then open http://localhost:8080. The page must be served over HTTP (not opened as a file) so the browser can load the WebAssembly module.

Building needs Rust with the `wasm32-unknown-unknown` target:

```
rustup target add wasm32-unknown-unknown
```

## Layout

- `core/`: the simulation engine in Rust (no dependencies).
- `web/`: the user interface (plain ES modules, no build step).
- `API.md`: the interface between the engine and the web layer.

## Sharing networks

**File → Send to Claude** copies a compact code (`ns1.…`) describing the whole network: only the settings that differ from factory defaults, compressed. **File → Open code…** loads one, and links of the form `https://dchebab.github.io/uplink/#lab=ns1.…` open a network directly.

## MCP server

`core/src/bin/netsim-mcp.rs` exposes the same engine as an MCP server over stdio (tools to add devices, cable them, type CLI lines, wait, check reachability, and export or load codes). Build it with `cargo build --release --bin netsim-mcp`.

## Assistant link (optional)

**File → Connect assistant** lets a remote helper drive the page: type into device consoles, add and cable devices, read state. Messages travel as AES-256-GCM ciphertext through comments on one issue of a private GitHub repository you own; GitHub only ever stores ciphertext. To use it, open the app once with `#setup=<key>~<owner>/<repo>~<issue>` (the key is stored only on that device) and provide a fine-grained token limited to that repository's issues. A relay server (`tools/relay/relay.mjs`) and a setup helper (`tools/relay/setup.mjs`) are included. For a step-by-step guide to connecting Claude Code, see [docs/ASSISTANT.md](docs/ASSISTANT.md).
