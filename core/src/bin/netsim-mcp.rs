// MCP server (stdio, JSON-RPC 2.0) exposing the netsim engine as tools.
use netsim::{cli, compact, device::{Kind, StpState, short_name2}, json, sim::*, util::*};
use std::io::{BufRead, Write};

fn esc(s: &str) -> String { json_str(s) }
fn text_result(id: &str, text: &str, is_err: bool) -> String {
    format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"content\":[{{\"type\":\"text\",\"text\":{}}}],\"isError\":{}}}}}", id, esc(text), is_err)
}
fn find_dev(s: &Sim, name: &str) -> Option<usize> {
    s.devs.iter().flatten().find(|d| d.name().eq_ignore_ascii_case(name)).map(|d| d.id).or_else(|| name.parse().ok().filter(|i| s.exists(*i)))
}
fn drain(s: &mut Sim, id: usize) -> String { std::mem::take(&mut s.consoles[id].out) }
fn run_lines(s: &mut Sim, id: usize, lines: &str) -> String {
    let mut o = drain(s, id);
    for l in lines.lines() {
        o.push_str(&cli::console_prompt(s, id)); o.push_str(l); o.push('\n');
        cli::console_input(s, id, l);
        // let async jobs (ping/traceroute/ssh) finish before the next line
        for _ in 0..120 { if !netsim::jobs::busy(s, id) { break; } let t = s.now + 500_000; s.run_until(t); o.push_str(&drain(s, id)); }
        o.push_str(&drain(s, id));
    }
    o.push_str(&cli::console_prompt(s, id));
    o
}
fn codec(mode: &str, input: &str) -> Result<String, String> {
    let py = if mode == "enc" {
        "import sys,zlib,base64;d=sys.stdin.buffer.read();c=zlib.compressobj(9,zlib.DEFLATED,-15);z=c.compress(d)+c.flush();print('ns1.'+base64.urlsafe_b64encode(z).decode().rstrip('='),end='')"
    } else {
        "import sys,zlib,base64,re;s=sys.stdin.read().strip();m=re.search(r'ns1\\.([A-Za-z0-9_-]+)',s);b=m.group(1);b+='='*(-len(b)%4);sys.stdout.buffer.write(zlib.decompress(base64.urlsafe_b64decode(b),-15))"
    };
    let mut ch = std::process::Command::new("python3").args(["-I", "-c", py]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    ch.stdin.take().unwrap().write_all(input.as_bytes()).map_err(|e| e.to_string())?;
    let out = ch.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() { return Err(String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("decode failed").to_string()); }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
fn summary(s: &Sim) -> String {
    let mut o = format!("time {:.1}s\n", s.now as f64 / 1e6);
    for d in s.devs.iter().flatten() {
        o.push_str(&format!("{} [{}]", d.name(), d.kind.model()));
        if d.kind.is_host() { let h = &d.host; o.push_str(&format!(" ip {}/{} gw {}{}", ip_str(h.ip), mask_len(h.mask).unwrap_or(0), ip_str(h.gw), if h.dhcp { " (dhcp)" } else { "" })); }
        o.push('\n');
        for (i, p) in d.ports.iter().enumerate() {
            if let Some((pd, pp)) = p.peer {
                let st = if !p.link_up { "down".to_string() } else if d.kind.is_switch() && p.switchport { let v = s.port_vlans(d.id, i); if v.iter().any(|x| s.stp_state(d.id, i, *x) == StpState::Forwarding) { "green".into() } else { "amber".into() } } else { "green".into() };
                o.push_str(&format!("  {} -> {} {} ({})\n", short_name2(&p.name), s.dev(pd).name(), short_name2(&s.dev(pd).ports[pp].name), st));
            }
        }
    }
    o
}

const TOOLS: &str = r#"[
{"name":"reset","description":"Start a new empty network.","inputSchema":{"type":"object","properties":{}}},
{"name":"add_device","description":"Add a device. kind: router (2911), switch (2960), l3switch (3560), pc, laptop, server. Optional x,y = position on the workspace in pixels (diagram style: routers ~y 110, switches ~y 280, PCs ~y 450; ~170 px apart). Devices without a position are auto-laid-out in the app.","inputSchema":{"type":"object","properties":{"kind":{"type":"string"},"name":{"type":"string"},"x":{"type":"number"},"y":{"type":"number"}},"required":["kind"]}},
{"name":"move","description":"Set a device's position on the workspace (pixels), carried in exported codes and lab links.","inputSchema":{"type":"object","properties":{"device":{"type":"string"},"x":{"type":"number"},"y":{"type":"number"}},"required":["device","x","y"]}},
{"name":"connect","description":"Cable two ports, e.g. R1 g0/1 to S1 g0/1.","inputSchema":{"type":"object","properties":{"a":{"type":"string"},"a_port":{"type":"string"},"b":{"type":"string"},"b_port":{"type":"string"}},"required":["a","a_port","b","b_port"]}},
{"name":"disconnect","description":"Unplug a port.","inputSchema":{"type":"object","properties":{"device":{"type":"string"},"port":{"type":"string"}},"required":["device","port"]}},
{"name":"cli","description":"Type lines (newline-separated) into a device console exactly as a user would; returns the transcript with prompts. Works for IOS devices and host Command Prompts (ping, tracert, ipconfig, ssh -l user ip). Long-running commands are waited for.","inputSchema":{"type":"object","properties":{"device":{"type":"string"},"lines":{"type":"string"}},"required":["device","lines"]}},
{"name":"host_ip","description":"Set a host's IP configuration (static) or mode dhcp.","inputSchema":{"type":"object","properties":{"device":{"type":"string"},"ip":{"type":"string"},"mask":{"type":"string"},"gateway":{"type":"string"},"dns":{"type":"string"},"dhcp":{"type":"boolean"}},"required":["device"]}},
{"name":"wait","description":"Advance simulated time by N seconds (STP takes ~30 s to converge without PortFast). Returns console output that arrived.","inputSchema":{"type":"object","properties":{"seconds":{"type":"number"}},"required":["seconds"]}},
{"name":"state","description":"Summary of devices, host IPs and cable/link-light states.","inputSchema":{"type":"object","properties":{}}},
{"name":"reach","description":"Check reachability without disturbing the live network: ping from a device to an IP in a cloned network.","inputSchema":{"type":"object","properties":{"from":{"type":"string"},"ip":{"type":"string"}},"required":["from","ip"]}},
{"name":"export_code","description":"Export the whole network as a compact ns1. code and a lab link (https://dchebab.github.io/uplink/#lab=...).","inputSchema":{"type":"object","properties":{}}},
{"name":"load_code","description":"Load a network from an ns1. code or lab link (what the user pastes from Send to Claude).","inputSchema":{"type":"object","properties":{"code":{"type":"string"}},"required":["code"]}},
{"name":"live","description":"Drive the USER'S open netsim page (not the local copy) through the encrypted relay; the user must have File → Connect assistant on. op: state | cli {device, lines} | running_config {device} | command_log {device?, since? (ms epoch, ISO, or "10m"), limit? (default 200), errors_only?} (every line typed into any console, with the prompt/mode and any error, user vs assistant) | add_device {kind, name, x?, y?} | remove_device {device} | connect {a, a_port, b, b_port} | disconnect {device, port} | move {device, x, y} | host_ip {device, ip, mask, gateway, dns | dhcp:true} | reach {from, ip} | export | load {code} | reset. Lines typed with cli appear in the user's CLI windows. Each call takes ~2-4 s.","inputSchema":{"type":"object","properties":{"op":{"type":"string"},"args":{"type":"object"},"timeout_s":{"type":"number"}},"required":["op"]}},
{"name":"live_status","description":"Is the user's netsim page connected to the relay? (seconds since it was last heard from)","inputSchema":{"type":"object","properties":{}}},
{"name":"fields","description":"List a device's gradable fields (name = value), the vocabulary scenario checks use.","inputSchema":{"type":"object","properties":{"device":{"type":"string"}},"required":["device"]}},
{"name":"grade","description":"Grade the current network against a scenario JSON ({checks:[{device,field,expect,op?,points,label} | {kind:'reach',from,to,fail?,points,label}]}) or a scenario file path. Returns score and per-check results.","inputSchema":{"type":"object","properties":{"scenario":{"type":"string"}},"required":["scenario"]}},
{"name":"show_compact","description":"Show the network as readable compact text (only non-default config).","inputSchema":{"type":"object","properties":{}}}
]"#;

fn call(s: &mut Sim, pos: &mut std::collections::BTreeMap<usize, (i64, i64)>, name: &str, a: &json::J) -> Result<String, String> {
    let g = |k: &str| a.get(k).and_then(|x| x.as_str()).map(|x| x.to_string());
    let dev = |s: &Sim, k: &str| -> Result<usize, String> { let n = g(k).ok_or(format!("missing {}", k))?; find_dev(s, &n).ok_or(format!("no device named {}", n)) };
    match name {
        "reset" => { *s = Sim::new(); pos.clear(); Ok("New empty network.".into()) }
        "move" => {
            let x = dev(s, "device")?;
            let (px, py) = (a.get("x").and_then(|v| v.as_f64()).ok_or("missing x")?, a.get("y").and_then(|v| v.as_f64()).ok_or("missing y")?);
            pos.insert(x, (px as i64, py as i64));
            Ok(format!("{} at {},{}", s.dev(x).name(), px as i64, py as i64))
        }
        "add_device" => {
            let k = Kind::parse(&g("kind").unwrap_or_default()).ok_or("kind must be router, switch, l3switch, pc, laptop or server")?;
            let id = s.add_device(k, g("name").unwrap_or_default().trim())?;
            if let (Some(px), Some(py)) = (a.get("x").and_then(|v| v.as_f64()), a.get("y").and_then(|v| v.as_f64())) { pos.insert(id, (px as i64, py as i64)); }
            Ok(format!("Added {} ({}) with ports: {}", s.dev(id).name(), k.model(), s.dev(id).ports.iter().map(|p| short_name2(&p.name)).collect::<Vec<_>>().join(" ")))
        }
        "connect" => {
            let (x, y) = (dev(s, "a")?, dev(s, "b")?);
            let px = s.dev(x).find_port(&g("a_port").unwrap_or_default()).ok_or("bad a_port")?;
            let py = s.dev(y).find_port(&g("b_port").unwrap_or_default()).ok_or("bad b_port")?;
            s.connect(x, px, y, py)?;
            Ok(format!("Connected {} {} <-> {} {}", s.dev(x).name(), s.dev(x).ports[px].name, s.dev(y).name(), s.dev(y).ports[py].name))
        }
        "disconnect" => { let x = dev(s, "device")?; let p = s.dev(x).find_port(&g("port").unwrap_or_default()).ok_or("bad port")?; s.disconnect(x, p); Ok("Unplugged.".into()) }
        "cli" => { let x = dev(s, "device")?; Ok(run_lines(s, x, &g("lines").unwrap_or_default())) }
        "host_ip" => {
            let x = dev(s, "device")?;
            if !s.dev(x).kind.is_host() { return Err("not a host".into()); }
            if a.get("dhcp").and_then(|v| v.as_bool()) == Some(true) { s.devm(x).host.dhcp = true; netsim::l3::dhcp_client_start(s, x); return Ok("DHCP requested; wait a few seconds.".into()); }
            let p = |k: &str| g(k).and_then(|v| parse_ip(&v)).unwrap_or(0);
            let h = &mut s.devm(x).host;
            h.dhcp = false; h.ip = p("ip"); h.mask = if p("mask") == 0 && h.ip != 0 { classful_mask(h.ip) } else { p("mask") }; h.gw = p("gateway"); h.dns = p("dns");
            Ok("Set.".into())
        }
        "wait" => {
            let secs = a.get("seconds").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.0, 3600.0);
            let t = s.now + (secs * 1e6) as u64; s.run_until(t);
            let mut o = String::new();
            let ids: Vec<usize> = s.devs.iter().flatten().map(|d| d.id).collect();
            for id in ids { let x = drain(s, id); if !x.trim().is_empty() { o.push_str(&format!("[{}]\n{}\n", s.dev(id).name(), x.trim_matches('\n'))); } }
            Ok(if o.is_empty() { format!("Advanced {} s. No new console output.", secs) } else { o })
        }
        "state" => Ok(summary(s)),
        "fields" => { let x = dev(s, "device")?; Ok(netsim::grade::fields(s, x).iter().map(|(k, v)| format!("{} = {}", k, v.replace('\n', " | "))).collect::<Vec<_>>().join("\n")) }
        "grade" => {
            let sc = g("scenario").unwrap_or_default();
            let txt = if sc.trim_start().starts_with('{') { sc } else { std::fs::read_to_string(sc.trim()).map_err(|e| e.to_string())? };
            let (score, max, items) = netsim::grade::grade(s, &txt)?;
            let mut o = format!("{}/{} ({:.1}%)\n", score, max, if max > 0.0 { score / max * 100.0 } else { 0.0 });
            for it in items { o.push_str(&format!("{} [{}] {} ({}) -- {}\n", if it.ok { "PASS" } else { "FAIL" }, it.points, it.label, it.id, it.detail)); }
            Ok(o)
        }
        "reach" => { let x = dev(s, "from")?; let ip = parse_ip(&g("ip").unwrap_or_default()).ok_or("bad ip")?; let (ok, lost) = netsim::jobs::reach(s, x, ip); Ok(format!("{} replies, {} lost", ok, lost)) }
        "export_code" => {
            let mut t = compact::unsqueeze(&compact::export(s));
            let lay: Vec<String> = pos.iter().filter(|(id, _)| s.exists(**id)).map(|(id, (x, y))| format!("{}:{},{}", id, (x + 5).div_euclid(10), (y + 5).div_euclid(10))).collect();
            if !lay.is_empty() { t.push_str(&format!("#L {}\n", lay.join(";"))); }
            let squeezed = compact::squeeze(&t); let c = codec("enc", &squeezed)?; Ok(format!("{}\n\nhttps://dchebab.github.io/uplink/#lab={}\n({} characters)", c, c, c.len())) }
        "load_code" => {
            let t = codec("dec", &g("code").unwrap_or_default())?;
            *s = compact::import(&t)?;
            pos.clear();
            if let Some(l) = t.lines().find(|l| l.starts_with("#L ")) {
                for part in l[3..].split(';') { if let Some((id, xy)) = part.split_once(':') { if let (Ok(id), Some((x, y))) = (id.parse::<usize>(), xy.split_once(',')) { if let (Ok(x), Ok(y)) = (x.parse::<i64>(), y.parse::<i64>()) { pos.insert(id, (x * 10, y * 10)); } } } }
            }
            Ok(format!("Loaded.\n{}", summary(s)))
        }
        "live" => {
            let op = g("op").ok_or("missing op")?;
            let args = a.get("args").map(json_of).unwrap_or_else(|| "{}".into());
            let t = a.get("timeout_s").and_then(|v| v.as_f64()).unwrap_or(60.0).clamp(5.0, 180.0);
            let body = format!("{{\"op\":{},\"args\":{},\"timeout_ms\":{}}}", esc(&op), args, (t * 1000.0) as u64);
            let r = relay_http("POST", "/call", &body, t as u64 + 10)?;
            let j = json::parse(&r).ok_or("bad relay reply")?;
            if let Some(e) = j.get("error").and_then(|x| x.as_str()) { return Err(e.to_string()); }
            Ok(j.get("text").and_then(|x| x.as_str()).unwrap_or(&r).to_string())
        }
        "live_status" => relay_http("GET", "/status", "", 10),
        "show_compact" => Ok(compact::unsqueeze(&compact::export(s))),
        _ => Err(format!("unknown tool {}", name)),
    }
}

// serialize a parsed JSON value back to text (for passing tool args through)
fn json_of(j: &json::J) -> String {
    match j {
        json::J::Null => "null".into(), json::J::Bool(b) => b.to_string(), json::J::Num(n) => format!("{}", n), json::J::Str(s) => esc(s),
        json::J::Arr(v) => format!("[{}]", v.iter().map(json_of).collect::<Vec<_>>().join(",")),
        json::J::Obj(v) => format!("{{{}}}", v.iter().map(|(k, x)| format!("{}:{}", esc(k), json_of(x))).collect::<Vec<_>>().join(",")),
    }
}
// tiny HTTP/1.1 client for the local relay (127.0.0.1:4380)
fn relay_http(method: &str, path: &str, body: &str, timeout_s: u64) -> Result<String, String> {
    use std::io::Read;
    let mut s = std::net::TcpStream::connect("127.0.0.1:4380").map_err(|_| "relay not running (start it with: node tools/relay/relay.mjs)".to_string())?;
    s.set_read_timeout(Some(std::time::Duration::from_secs(timeout_s))).ok();
    let req = format!("{} {} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", method, path, body.len(), body);
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut resp = String::new();
    s.read_to_string(&mut resp).map_err(|e| e.to_string())?;
    Ok(resp.split_once("\r\n\r\n").map(|x| x.1.to_string()).unwrap_or(resp))
}

fn main() {
    let mut s = Sim::new();
    let mut pos = std::collections::BTreeMap::new();
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() { continue; }
        let Some(msg) = json::parse(&line) else { continue };
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let id = match msg.get("id") { Some(json::J::Num(n)) => format!("{}", *n as i64), Some(json::J::Str(x)) => esc(x), _ => continue };
        let resp = match method {
            "initialize" => format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"protocolVersion\":\"2024-11-05\",\"capabilities\":{{\"tools\":{{}}}},\"serverInfo\":{{\"name\":\"netsim\",\"version\":\"0.1\"}}}}}}", id),
            "tools/list" => format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{\"tools\":{}}}}}", id, TOOLS.replace('\n', "")),
            "tools/call" => {
                let p = msg.get("params");
                let name = p.and_then(|p| p.get("name")).and_then(|n| n.as_str()).unwrap_or("");
                let empty = json::J::Obj(vec![]);
                let args = p.and_then(|p| p.get("arguments")).unwrap_or(&empty);
                match call(&mut s, &mut pos, name, args) { Ok(t) => text_result(&id, &t, false), Err(e) => text_result(&id, &e, true) }
            }
            "ping" => format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"result\":{{}}}}", id),
            _ => format!("{{\"jsonrpc\":\"2.0\",\"id\":{},\"error\":{{\"code\":-32601,\"message\":\"method not found\"}}}}", id),
        };
        let _ = writeln!(out, "{}", resp);
        let _ = out.flush();
    }
}
