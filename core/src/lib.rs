// netsim engine: C-ABI exports for the web layer (see ../API.md).
pub mod util;
pub mod net;
pub mod device;
pub mod sim;
pub mod l3;
pub mod ospf;
pub mod jobs;
pub mod cli;
pub mod cmds;
pub mod show;
pub mod host;
pub mod json;
pub mod compact;
pub mod grade;

use device::*;
use sim::*;
use util::*;
use std::cell::RefCell;

thread_local! {
    static SIM: RefCell<Sim> = RefCell::new(Sim::new());
    static RESULT: RefCell<Vec<u8>> = RefCell::new(Vec::new());
    static LAST_ERR: RefCell<String> = RefCell::new(String::new());
}
fn with<R>(f: impl FnOnce(&mut Sim) -> R) -> R { SIM.with(|s| f(&mut s.borrow_mut())) }
fn ret(s: String) -> u32 { let n = s.len() as u32; RESULT.with(|r| *r.borrow_mut() = s.into_bytes()); n }
fn err(s: &str) { LAST_ERR.with(|e| *e.borrow_mut() = s.to_string()); }
unsafe fn arg(ptr: *const u8, len: u32) -> String {
    if ptr.is_null() || len == 0 { return String::new(); }
    String::from_utf8_lossy(std::slice::from_raw_parts(ptr, len as usize)).into_owned()
}

#[no_mangle] pub extern "C" fn ns_alloc(len: u32) -> *mut u8 { let mut v = Vec::<u8>::with_capacity(len.max(1) as usize); let p = v.as_mut_ptr(); std::mem::forget(v); p }
#[no_mangle] pub unsafe extern "C" fn ns_free(ptr: *mut u8, len: u32) { if !ptr.is_null() { drop(Vec::from_raw_parts(ptr, 0, len.max(1) as usize)); } }
#[no_mangle] pub extern "C" fn ns_result_ptr() -> *const u8 { RESULT.with(|r| r.borrow().as_ptr()) }
#[no_mangle] pub extern "C" fn ns_last_error() -> u32 { let e = LAST_ERR.with(|e| e.borrow().clone()); ret(e) }

#[no_mangle] pub extern "C" fn ns_init() -> u32 { with(|s| *s = Sim::new()); ret("netsim 0.1".into()) }
#[no_mangle] pub extern "C" fn ns_tick(ms: u32) -> u32 { with(|s| { let t = s.now + ms as u64 * 1000; s.run_until(t) }) }
#[no_mangle] pub extern "C" fn ns_time() -> f64 { with(|s| s.now as f64 / 1000.0) }
#[no_mangle] pub extern "C" fn ns_step() -> u32 { with(|s| s.step() as u32) }

#[no_mangle] pub unsafe extern "C" fn ns_add_device(kp: *const u8, kl: u32, np: *const u8, nl: u32) -> i32 {
    let kind = arg(kp, kl); let name = arg(np, nl);
    let Some(k) = Kind::parse(&kind) else { err("Unknown device type."); return -1 };
    with(|s| match s.add_device(k, name.trim()) { Ok(id) => id as i32, Err(e) => { err(&e); -1 } })
}
#[no_mangle] pub extern "C" fn ns_remove_device(id: u32) -> i32 { with(|s| if s.remove_device(id as usize) { 0 } else { -1 }) }
#[no_mangle] pub unsafe extern "C" fn ns_connect(a: u32, pap: *const u8, pal: u32, b: u32, pbp: *const u8, pbl: u32) -> i32 {
    let (pa, pb) = (arg(pap, pal), arg(pbp, pbl));
    with(|s| {
        let (a, b) = (a as usize, b as usize);
        if !s.exists(a) || !s.exists(b) { err("No such device."); return -1; }
        let Some(ia) = s.dev(a).find_port(&pa) else { err(&format!("{} has no port {}.", s.dev(a).name(), pa)); return -1 };
        let Some(ib) = s.dev(b).find_port(&pb) else { err(&format!("{} has no port {}.", s.dev(b).name(), pb)); return -1 };
        match s.connect(a, ia, b, ib) { Ok(()) => 0, Err(e) => { err(&e); -1 } }
    })
}
#[no_mangle] pub unsafe extern "C" fn ns_disconnect(id: u32, pp: *const u8, pl: u32) -> i32 {
    let p = arg(pp, pl);
    with(|s| { let id = id as usize; if !s.exists(id) { return -1; } match s.dev(id).find_port(&p) { Some(i) => if s.disconnect(id, i) { 0 } else { -1 }, None => -1 } })
}

fn port_light(s: &Sim, d: usize, i: usize) -> (&'static str, &'static str) {
    let p = &s.dev(d).ports[i];
    if p.err_disabled.is_some() { return ("err-disabled", "red"); }
    if p.shutdown { return ("admin-down", if p.peer.is_some() { "red" } else { "off" }); }
    if p.peer.is_none() { return ("down", "off"); }
    if !p.link_up { return ("down", "red"); }
    if s.dev(d).kind.is_switch() && p.switchport {
        let vl = s.port_vlans(d, i);
        if vl.iter().any(|v| s.stp_state(d, i, *v) == StpState::Forwarding) { ("up", "green") } else { ("up", "amber") }
    } else { ("up", "green") }
}
#[no_mangle] pub extern "C" fn ns_state() -> u32 {
    let j = with(|s| {
        let mut o = format!("{{\"time\":{},\"devices\":[", s.now as f64 / 1000.0);
        let mut first = true;
        let mut links = vec![];
        for d in s.devs.iter().flatten() {
            if !first { o.push(','); } first = false;
            o.push_str(&format!("{{\"id\":{},\"kind\":\"{}\",\"model\":\"{}\",\"name\":{},\"ports\":[", d.id, d.kind.as_str(), d.kind.model(), json_str(d.name())));
            for (i, p) in d.ports.iter().enumerate() {
                if i > 0 { o.push(','); }
                let (link, light) = port_light(s, d.id, i);
                let peer = match p.peer { Some((pd, pp)) => format!("{{\"id\":{},\"port\":{}}}", pd, json_str(&s.dev(pd).ports[pp].name)), None => "null".into() };
                o.push_str(&format!("{{\"name\":{},\"short\":{},\"link\":\"{}\",\"light\":\"{}\",\"peer\":{}}}", json_str(&p.name), json_str(&short_name2(&p.name)), link, light, peer));
                if let Some((pd, pp)) = p.peer { if (d.id, i) < (pd, pp) { links.push((d.id, p.name.clone(), pd, s.dev(pd).ports[pp].name.clone(), p.link_up)); } }
            }
            o.push_str("]}");
        }
        o.push_str("],\"links\":[");
        for (i, l) in links.iter().enumerate() {
            if i > 0 { o.push(','); }
            o.push_str(&format!("{{\"a\":{},\"pa\":{},\"b\":{},\"pb\":{},\"up\":{}}}", l.0, json_str(&l.1), l.2, json_str(&l.3), l.4));
        }
        o.push_str("]}");
        o
    });
    ret(j)
}

// ---------------- consoles ----------------
#[no_mangle] pub unsafe extern "C" fn ns_console_input(id: u32, p: *const u8, l: u32) -> u32 {
    let line = arg(p, l);
    with(|s| { let id = id as usize; if s.exists(id) { cli::console_input(s, id, &line); } });
    0
}
#[no_mangle] pub extern "C" fn ns_console_read(id: u32) -> u32 {
    let t = with(|s| { let id = id as usize; if id < s.consoles.len() { std::mem::take(&mut s.consoles[id].out) } else { String::new() } });
    ret(t)
}
#[no_mangle] pub extern "C" fn ns_console_prompt(id: u32) -> u32 { let t = with(|s| if s.exists(id as usize) { cli::console_prompt(s, id as usize) } else { String::new() }); ret(t) }
fn active_mode(s: &Sim, id: usize) -> Option<char> { cli::console_mode_char(s, id) }
#[no_mangle] pub unsafe extern "C" fn ns_console_complete(id: u32, p: *const u8, l: u32) -> u32 {
    let line = arg(p, l);
    let t = with(|s| {
        let id = id as usize;
        if !s.exists(id) { return line.clone(); }
        let Some(m) = active_mode(s, id) else { return line.clone() };
        let (pre, body, mc) = split_prefix(m, &line);
        format!("{}{}", pre, cli::complete(mc, &body))
    });
    ret(t)
}
// "no ..." / "do ..." are handled as prefixes for help and completion.
fn split_prefix(m: char, line: &str) -> (String, String, char) {
    let config = !matches!(m, 'U' | 'P');
    let toks = cli::tokenize(line);
    if config && toks.len() >= 1 && (line.len() > toks[0].1 + toks[0].0.len()) {
        let w = toks[0].0.to_ascii_lowercase();
        if w == "no" { let off = toks.get(1).map(|x| x.1).unwrap_or(line.len()); return (line[..off].to_string(), line[off..].to_string(), m); }
        if w == "do" { let off = toks.get(1).map(|x| x.1).unwrap_or(line.len()); return (line[..off].to_string(), line[off..].to_string(), 'P'); }
    }
    (String::new(), line.to_string(), m)
}
#[no_mangle] pub unsafe extern "C" fn ns_console_help(id: u32, p: *const u8, l: u32) -> u32 {
    let line = arg(p, l);
    let t = with(|s| {
        let id = id as usize;
        if !s.exists(id) { return String::new(); }
        if s.consoles[id].host && s.consoles[id].remote.is_none() { return String::new(); }
        let Some(m) = active_mode(s, id) else { return String::new() };
        let (_, body, mc) = split_prefix(m, &line);
        let mut h = cli::help(mc, &body);
        if body.trim().is_empty() && !matches!(mc, 'U' | 'P') && line.trim().is_empty() {
            // config modes list "do" and "no" too
            h = h.replace("  end ", "  do                  To run exec commands in config mode\n  end ").to_string();
            if !h.contains("  no ") { h.push_str("  no                  Negate a command or set its defaults\n"); }
        }
        h
    });
    ret(t)
}
#[no_mangle] pub extern "C" fn ns_console_flags(id: u32) -> u32 {
    with(|s| {
        let id = id as usize;
        if !s.exists(id) { return 0; }
        let mut f = 0;
        if !s.consoles[id].host || s.consoles[id].remote.is_some() { if cli::password_flag(s, id) { f |= 1; } }
        if jobs::busy(s, id) { f |= 2; }
        f
    })
}
#[no_mangle] pub extern "C" fn ns_console_break(id: u32) -> u32 { with(|s| { let id = id as usize; if s.exists(id) { jobs::cancel(s, id); } }); 0 }

// ---------------- host settings ----------------
#[no_mangle] pub extern "C" fn ns_host_get(id: u32) -> u32 {
    let t = with(|s| {
        let id = id as usize;
        if !s.exists(id) { return "{}".into(); }
        let d = s.dev(id);
        let h = &d.host;
        let ip = |v: u32| if v == 0 { String::new() } else { ip_str(v) };
        format!("{{\"mode\":\"{}\",\"ip\":\"{}\",\"mask\":\"{}\",\"gateway\":\"{}\",\"dns\":\"{}\",\"mac\":\"{}\",\"dhcpStatus\":{}}}", if h.dhcp { "dhcp" } else { "static" }, ip(h.ip), ip(h.mask), ip(h.gw), ip(h.dns), mac_dotted_upper(&d.ports[0].mac), json_str(&h.dhcp_status))
    });
    ret(t)
}
#[no_mangle] pub unsafe extern "C" fn ns_host_set(id: u32, p: *const u8, l: u32) -> i32 {
    let txt = arg(p, l);
    let Some(v) = json::parse(&txt) else { err("Bad JSON."); return -1 };
    with(|s| {
        let id = id as usize;
        if !s.exists(id) || !s.dev(id).kind.is_host() { err("Not a host."); return -1; }
        let mode = v.get("mode").and_then(|x| x.as_str()).unwrap_or("static").to_string();
        if mode == "dhcp" {
            s.devm(id).host.dhcp = true;
            l3::dhcp_client_start(s, id);
            return 0;
        }
        let f = |k: &str| -> Result<u32, String> {
            let t = v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            if t.is_empty() { return Ok(0); }
            parse_ip(&t).ok_or(format!("Invalid {} address.", k))
        };
        let (ip, mask, gw, dns) = match (f("ip"), f("mask"), f("gateway"), f("dns")) { (Ok(a), Ok(b), Ok(c), Ok(d)) => (a, b, c, d), (Err(e), ..) | (_, Err(e), ..) | (_, _, Err(e), _) | (_, _, _, Err(e)) => { err(&e); return -1; } };
        let mask = if ip != 0 && mask == 0 { classful_mask(ip) } else { mask };
        if mask != 0 && mask_len(mask).is_none() { err("Invalid subnet mask."); return -1; }
        jobs::stop_dhcp(s, id);
        let h = &mut s.devm(id).host;
        h.dhcp = false; h.ip = ip; h.mask = mask; h.gw = gw; h.dns = dns; h.dhcp_status.clear();
        s.devm(id).arp.clear();
        0
    })
}

// ---------------- save / load ----------------
#[no_mangle] pub extern "C" fn ns_save() -> u32 {
    let t = with(|s| {
        let mut o = String::from("{\"format\":\"netsim-sim-1\",\"devices\":[");
        let mut first = true;
        for d in s.devs.iter().flatten() {
            if !first { o.push(','); } first = false;
            let running = if d.kind.is_ios() { show::running_config(s, d.id, true) } else { String::new() };
            let h = &d.host;
            o.push_str(&format!("{{\"id\":{},\"kind\":\"{}\",\"name\":{},\"running\":{},\"startup\":{},\"host\":{{\"dhcp\":{},\"ip\":{},\"mask\":{},\"gw\":{},\"dns\":{}}}}}",
                d.id, d.kind.as_str(), json_str(d.name()), json_str(&running), d.startup.as_ref().map(|x| json_str(x)).unwrap_or_else(|| "null".into()), h.dhcp, h.ip, h.mask, h.gw, h.dns));
        }
        o.push_str("],\"links\":[");
        let mut first = true;
        for d in s.devs.iter().flatten() {
            for p in &d.ports {
                if let Some((pd, pp)) = p.peer {
                    if (d.id, p.name.as_str()) < (pd, s.dev(pd).ports[pp].name.as_str()) || (d.id < pd) {
                        if d.id > pd { continue; }
                        if d.id == pd && p.name > s.dev(pd).ports[pp].name { continue; }
                        if !first { o.push(','); } first = false;
                        o.push_str(&format!("{{\"a\":{},\"pa\":{},\"b\":{},\"pb\":{}}}", d.id, json_str(&p.name), pd, json_str(&s.dev(pd).ports[pp].name)));
                    }
                }
            }
        }
        o.push_str("]}");
        o
    });
    ret(t)
}
#[no_mangle] pub unsafe extern "C" fn ns_load(p: *const u8, l: u32) -> i32 {
    let txt = arg(p, l);
    let Some(v) = json::parse(&txt) else { err("Bad JSON."); return -1 };
    with(|s| {
        let mut n = Sim::new();
        let Some(devs) = v.get("devices").and_then(|x| x.as_arr()) else { err("No devices."); return -1 };
        let mut list: Vec<&json::J> = devs.iter().collect();
        list.sort_by_key(|d| d.get("id").and_then(|x| x.as_f64()).unwrap_or(0.0) as usize);
        for d in &list {
            let id = d.get("id").and_then(|x| x.as_f64()).unwrap_or(0.0) as usize;
            let Some(kind) = d.get("kind").and_then(|x| x.as_str()).and_then(Kind::parse) else { continue };
            if id > 1000 { err("Device id too large."); return -1; }
            while n.devs.len() < id { n.devs.push(None); n.consoles.push(cli::Console::new(n.consoles.len(), Kind::Pc)); }
            let name = d.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let Ok(nid) = n.add_device(kind, &name) else { continue };
            if let Some(r) = d.get("running").and_then(|x| x.as_str()) { if !r.is_empty() { cmds::apply_config(&mut n, nid, r); } }
            if let Some(st) = d.get("startup").and_then(|x| x.as_str()) { n.devm(nid).startup = Some(st.to_string()); }
            if let Some(h) = d.get("host") {
                let g = |k: &str| h.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0) as u32;
                let dm = n.devm(nid);
                dm.host.ip = g("ip"); dm.host.mask = g("mask"); dm.host.gw = g("gw"); dm.host.dns = g("dns");
                dm.host.dhcp = h.get("dhcp").and_then(|x| x.as_bool()).unwrap_or(false);
            }
            n.devm(nid).config_changed = false;
            n.consoles[nid].out.clear();
        }
        if let Some(links) = v.get("links").and_then(|x| x.as_arr()) {
            n.quiet = true;
            for l in links {
                let a = l.get("a").and_then(|x| x.as_f64()).unwrap_or(-1.0) as usize;
                let b = l.get("b").and_then(|x| x.as_f64()).unwrap_or(-1.0) as usize;
                let pa = l.get("pa").and_then(|x| x.as_str()).unwrap_or("");
                let pb = l.get("pb").and_then(|x| x.as_str()).unwrap_or("");
                if !n.exists(a) || !n.exists(b) { continue; }
                if let (Some(ia), Some(ib)) = (n.dev(a).find_port(pa), n.dev(b).find_port(pb)) { let _ = n.connect(a, ia, b, ib); }
            }
            n.quiet = false;
        }
        for c in n.consoles.iter_mut() { c.out.clear(); if !c.host { c.out = "\n\nPress RETURN to get started!\n\n\n".into(); } }
        let ids: Vec<usize> = n.devs.iter().flatten().filter(|d| d.kind.is_host() && d.host.dhcp).map(|d| d.id).collect();
        for id in ids { l3::dhcp_client_start(&mut n, id); }
        *s = n;
        0
    })
}

// ---------------- capture ----------------
#[no_mangle] pub extern "C" fn ns_capture(on: u32) -> u32 { with(|s| { s.capture = on != 0; if !s.capture { s.cap.clear(); } }); 0 }
#[no_mangle] pub extern "C" fn ns_capture_read() -> u32 {
    let t = with(|s| {
        let evs = std::mem::take(&mut s.cap);
        let mut o = String::from("[");
        for (i, e) in evs.iter().enumerate() {
            if i > 0 { o.push(','); }
            let layers: Vec<String> = e.layers.iter().map(|l| json_str(l)).collect();
            o.push_str(&format!("{{\"t\":{},\"from\":{},\"fromPort\":{},\"to\":{},\"toPort\":{},\"proto\":\"{}\",\"summary\":{},\"layers\":[{}],\"dropped\":{},\"reason\":{}}}",
                e.t as f64 / 1000.0, e.from, json_str(&e.from_port), e.to, json_str(&e.to_port), e.proto, json_str(&e.summary), layers.join(","), e.dropped, json_str(&e.reason)));
        }
        o.push(']');
        o
    });
    ret(t)
}

// ---------------- grading ----------------
#[no_mangle] pub extern "C" fn ns_running_config(id: u32) -> u32 { let t = with(|s| if s.exists(id as usize) && s.dev(id as usize).kind.is_ios() { show::running_config(s, id as usize, false) } else { String::new() }); ret(t) }
#[no_mangle] pub unsafe extern "C" fn ns_query(id: u32, p: *const u8, l: u32) -> u32 {
    let what = arg(p, l);
    let t = with(|s| {
        let d = id as usize;
        if !s.exists(d) { return "null".into(); }
        let dev = s.dev(d);
        match what.as_str() {
            "vlans" => format!("[{}]", dev.cfg.vlans.iter().map(|(v, n)| format!("{{\"id\":{},\"name\":{},\"ports\":[{}]}}", v, json_str(n), dev.ports.iter().filter(|p| p.switchport && !p.oper_trunk && p.access_vlan == *v).map(|p| json_str(&short_name2(&p.name))).collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(",")),
            "trunks" => format!("[{}]", dev.ports.iter().enumerate().filter(|(_, p)| p.switchport && p.oper_trunk).map(|(i, p)| format!("{{\"port\":{},\"native\":{},\"allowed\":{},\"active\":{}}}", json_str(&short_name2(&p.name)), p.native, json_str(&if p.allowed.is_all() { "1-4094".into() } else { p.allowed.to_ranges() }), json_str(&ranges_str(&s.port_vlans(d, i))))).collect::<Vec<_>>().join(",")),
            "stp" => format!("[{}]", dev.stp.iter().map(|(v, i)| format!("{{\"vlan\":{},\"root\":{},\"isRoot\":{},\"bridgePriority\":{},\"mode\":\"{}\",\"ports\":[{}]}}", v, json_str(&format!("{}.{}", i.root.0, mac_dotted(&i.root.1))), i.root == (dev.stp_bridge_prio(*v), dev.base_mac), dev.stp_bridge_prio(*v), if dev.cfg.stp_mode == StpMode::Rapid { "rapid-pvst" } else { "pvst" },
                i.ports.iter().map(|(p, sp)| format!("{{\"port\":{},\"role\":\"{:?}\",\"state\":\"{:?}\"}}", json_str(&short_name2(&dev.ports[*p].name)), sp.role, sp.state)).collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(",")),
            "mac" => format!("[{}]", dev.mac_table.iter().map(|e| format!("{{\"vlan\":{},\"mac\":\"{}\",\"port\":{}}}", e.vlan, mac_dotted(&e.mac), json_str(&short_name2(&dev.ports[e.port].name)))).collect::<Vec<_>>().join(",")),
            "arp" => format!("[{}]", dev.arp.iter().map(|e| format!("{{\"ip\":\"{}\",\"mac\":\"{}\"}}", ip_str(e.ip), mac_dotted(&e.mac))).collect::<Vec<_>>().join(",")),
            "routes" => format!("[{}]", if dev.routes_enabled() { l3::route_table(s, d) } else { vec![] }.iter().map(|r| format!("{{\"code\":\"{}\",\"prefix\":\"{}/{}\",\"nh\":{},\"iface\":{}}}", r.code, ip_str(r.net), mask_len(r.mask).unwrap_or(0), r.nh.map(|x| json_str(&ip_str(x))).unwrap_or_else(|| "null".into()), r.iface.map(|i| json_str(&dev.if_name(i))).unwrap_or_else(|| "null".into()))).collect::<Vec<_>>().join(",")),
            "interfaces" => format!("[{}]", dev.l3_ifaces().into_iter().chain(dev.ports.iter().enumerate().filter(|(_, p)| p.switchport).map(|(i, _)| IfRef::Port(i))).map(|r| { let (st, pr) = show::if_status(s, d, r); format!("{{\"name\":{},\"ip\":{},\"status\":\"{}\",\"protocol\":\"{}\"}}", json_str(&dev.if_name(r)), dev.l3(r).and_then(|l| l.ip).map(|(a, m)| json_str(&format!("{}/{}", ip_str(a), mask_len(m).unwrap_or(0)))).unwrap_or_else(|| "null".into()), st, pr) }).collect::<Vec<_>>().join(",")),
            _ => "null".into(),
        }
    });
    ret(t)
}
#[no_mangle] pub unsafe extern "C" fn ns_reach(from: u32, p: *const u8, l: u32) -> u32 {
    let ip = arg(p, l);
    let t = with(|s| {
        let Some(dst) = parse_ip(&ip) else { return "{\"ok\":false,\"replies\":0,\"lost\":0}".into() };
        if !s.exists(from as usize) { return "{\"ok\":false,\"replies\":0,\"lost\":0}".into(); }
        let (ok, lost) = jobs::reach(s, from as usize, dst);
        format!("{{\"ok\":{},\"replies\":{},\"lost\":{}}}", ok > 0, ok, lost)
    });
    ret(t)
}

// ---------------- scenario grading ----------------
#[no_mangle] pub extern "C" fn ns_fields(id: u32) -> u32 {
    let t = with(|s| if s.exists(id as usize) { grade::fields_json(s, id as usize) } else { "null".into() });
    ret(t)
}
#[no_mangle] pub unsafe extern "C" fn ns_grade(p: *const u8, l: u32) -> u32 {
    let sc = arg(p, l);
    match with(|s| grade::grade_json(s, &sc)) { Ok(t) => ret(t), Err(e) => { err(&e); ret(String::new()) } }
}

// ---------------- compact codes ----------------
#[no_mangle] pub extern "C" fn ns_export_compact() -> u32 { let t = with(|s| compact::export(s)); ret(t) }
#[no_mangle] pub unsafe extern "C" fn ns_import_compact(p: *const u8, l: u32) -> i32 {
    let txt = arg(p, l);
    match compact::import(&txt) { Ok(n) => { with(|s| *s = n); 0 } Err(e) => { err(&e); -1 } }
}
