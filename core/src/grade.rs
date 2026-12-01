// Scenario grading: every device exposes a flat list of named fields (hostname, interface IPs, VLANs,
// lines, ACLs, NAT, OSPF, DHCP, host settings). A scenario lists checks against those fields plus
// end-to-end reachability tests, each worth some points.
use crate::device::*;
use crate::json::J;
use crate::sim::Sim;
use crate::util::*;
use crate::{jobs, show};

fn b(x: bool) -> String { if x { "yes".into() } else { "no".into() } }

fn port_mode(p: &Port) -> &'static str {
    match p.mode { SwMode::Access => "access", SwMode::Trunk => "trunk", SwMode::DynAuto => "dynamic auto", SwMode::DynDesirable => "dynamic desirable" }
}
fn login_str(l: &LoginMode) -> &'static str { match l { LoginMode::None => "none", LoginMode::Line => "line", LoginMode::Local => "local" } }

fn l3_fields(o: &mut Vec<(String, String)>, pre: &str, l: &L3) {
    if let Some((a, m)) = l.ip { o.push((format!("{} ip", pre), ip_str(a))); o.push((format!("{} mask", pre), ip_str(m))); }
    if l.dhcp { o.push((format!("{} ip", pre), "dhcp".into())); }
    if !l.desc.is_empty() { o.push((format!("{} description", pre), l.desc.clone())); }
    if let Some(a) = &l.acl_in { o.push((format!("{} acl in", pre), a.clone())); }
    if let Some(a) = &l.acl_out { o.push((format!("{} acl out", pre), a.clone())); }
    if l.nat != 0 { o.push((format!("{} nat", pre), if l.nat == 1 { "inside" } else { "outside" }.into())); }
    if !l.helpers.is_empty() { o.push((format!("{} helper", pre), l.helpers.iter().map(|h| ip_str(*h)).collect::<Vec<_>>().join(" "))); }
}

fn line_fields(o: &mut Vec<(String, String)>, pre: &str, l: &Line) {
    if let Some(p) = &l.password { o.push((format!("{} password", pre), p.clone())); }
    o.push((format!("{} login", pre), login_str(&l.login).into()));
    if let Some(t) = &l.transport { o.push((format!("{} transport", pre), t.clone())); }
    if let Some((m, s)) = l.exec_timeout { o.push((format!("{} exec-timeout", pre), format!("{} {}", m, s))); }
    if let Some(a) = &l.access_class { o.push((format!("{} access-class", pre), a.clone())); }
    if let Some(p) = l.privilege { o.push((format!("{} privilege", pre), p.to_string())); }
}

/// All gradable fields of one device, as (name, value). Names are lower-case; interface names are canonical.
pub fn fields(s: &Sim, d: usize) -> Vec<(String, String)> {
    let dev = s.dev(d);
    let c = &dev.cfg;
    let mut o: Vec<(String, String)> = vec![];
    o.push(("hostname".into(), c.hostname.clone()));
    if dev.kind.is_host() {
        let h = &dev.host;
        o.push(("dhcp".into(), b(h.dhcp)));
        if h.ip != 0 { o.push(("ip".into(), ip_str(h.ip))); o.push(("mask".into(), ip_str(h.mask))); }
        if h.gw != 0 { o.push(("gateway".into(), ip_str(h.gw))); }
        if h.dns != 0 { o.push(("dns".into(), ip_str(h.dns))); }
        return o;
    }
    if let Some(x) = &c.enable_secret { o.push(("enable secret".into(), x.clone())); }
    if let Some(x) = &c.enable_password { o.push(("enable password".into(), x.clone())); }
    o.push(("service password-encryption".into(), b(c.pw_encryption)));
    if let Some(x) = &c.banner_motd { o.push(("banner motd".into(), x.clone())); }
    if let Some(x) = &c.domain { o.push(("domain name".into(), x.clone())); }
    o.push(("domain lookup".into(), b(c.domain_lookup)));
    if let Some(g) = c.default_gateway { o.push(("default gateway".into(), ip_str(g))); }
    if dev.kind == Kind::L3Switch { o.push(("ip routing".into(), b(c.ip_routing))); }
    if let Some(n) = c.rsa_bits { o.push(("rsa bits".into(), n.to_string())); }
    if let Some(v) = c.ssh_version { o.push(("ssh version".into(), v.to_string())); }
    if let Some(n) = c.min_pw_len { o.push(("min password length".into(), n.to_string())); }
    if let Some((a, t, w)) = c.login_block { o.push(("login block-for".into(), format!("{} {} {}", a, t, w))); }
    for u in &c.users {
        o.push((format!("user {}", u.name), u.pw.clone()));
        o.push((format!("user {} secret", u.name), b(u.secret)));
        if let Some(p) = u.privilege { o.push((format!("user {} privilege", u.name), p.to_string())); }
    }
    line_fields(&mut o, "console", &c.con);
    for (i, l) in c.vty.iter().enumerate().take(c.vty_count.max(5)) { line_fields(&mut o, &format!("vty {}", i), l); }

    // switching
    if dev.kind.is_switch() {
        for (v, n) in &c.vlans { o.push((format!("vlan {}", v), n.clone())); }
        o.push(("stp mode".into(), if c.stp_mode == StpMode::Rapid { "rapid-pvst" } else { "pvst" }.into()));
        for (v, inst) in &dev.stp {
            o.push((format!("stp vlan {} priority", v), dev.stp_bridge_prio(*v).to_string()));
            o.push((format!("stp vlan {} root", v), b(inst.root == (dev.stp_bridge_prio(*v), dev.base_mac))));
        }
    }

    for (i, p) in dev.ports.iter().enumerate() {
        let pre = format!("if {}", p.name);
        o.push((format!("{} shutdown", pre), b(p.shutdown)));
        let (st, pr) = show::if_status(s, d, IfRef::Port(i));
        o.push((format!("{} status", pre), format!("{}/{}", st, pr)));
        if !p.desc.is_empty() { o.push((format!("{} description", pre), p.desc.clone())); }
        if p.switchport {
            o.push((format!("{} mode", pre), port_mode(p).into()));
            o.push((format!("{} trunking", pre), b(p.oper_trunk)));
            o.push((format!("{} access vlan", pre), p.access_vlan.to_string()));
            o.push((format!("{} native vlan", pre), p.native.to_string()));
            o.push((format!("{} allowed vlans", pre), if p.allowed.is_all() { "all".into() } else { p.allowed.to_ranges() }));
            o.push((format!("{} nonegotiate", pre), b(p.nonegotiate)));
            if let Some(v) = p.voice_vlan { o.push((format!("{} voice vlan", pre), v.to_string())); }
            o.push((format!("{} portfast", pre), b(p.portfast.unwrap_or(c.portfast_default && p.mode == SwMode::Access))));
            o.push((format!("{} bpduguard", pre), b(p.bpduguard.unwrap_or(c.bpduguard_default && p.portfast.unwrap_or(c.portfast_default)))));
            o.push((format!("{} port-security", pre), b(p.psec.enabled)));
            if p.psec.enabled {
                o.push((format!("{} port-security maximum", pre), p.psec.max.to_string()));
                o.push((format!("{} port-security violation", pre), match p.psec.violation { Viol::Shutdown => "shutdown", Viol::Restrict => "restrict", Viol::Protect => "protect" }.into()));
                o.push((format!("{} port-security sticky", pre), b(p.psec.sticky)));
            }
        } else {
            l3_fields(&mut o, &pre, &p.l3);
        }
    }
    for (i, si) in dev.subifs.iter().enumerate() {
        let pre = format!("if {}", dev.if_name(IfRef::Sub(i)));
        if let Some(v) = si.encap { o.push((format!("{} dot1q", pre), if si.native { format!("{} native", v) } else { v.to_string() })); }
        o.push((format!("{} shutdown", pre), b(si.l3.shutdown)));
        l3_fields(&mut o, &pre, &si.l3);
    }
    for sv in &dev.svis {
        let pre = format!("if Vlan{}", sv.vlan);
        o.push((format!("{} shutdown", pre), b(sv.l3.shutdown)));
        l3_fields(&mut o, &pre, &sv.l3);
    }
    for lo in &dev.loopbacks { l3_fields(&mut o, &format!("if Loopback{}", lo.num), &lo.l3); }

    // routing
    for r in &c.routes {
        let via = match (&r.nh, &r.iface) { (Some(n), _) => ip_str(*n), (None, Some(i)) => i.clone(), _ => String::new() };
        o.push((format!("route {} {}", ip_str(r.net), ip_str(r.mask)), via));
    }
    for os in &c.ospf {
        let pre = format!("ospf {}", os.pid);
        o.push((pre.clone(), "yes".into()));
        if let Some(r) = os.router_id { o.push((format!("{} router-id", pre), ip_str(r))); }
        for n in &os.networks { o.push((format!("{} network {} {}", pre, ip_str(n.net), ip_str(n.wildcard)), format!("area {}", n.area))); }
        if os.passive_default { o.push((format!("{} passive default", pre), "yes".into())); }
        for p in &os.passive { o.push((format!("{} passive {}", pre, p), "yes".into())); }
        o.push((format!("{} default-information originate", pre), b(os.default_originate)));
        if let Some(x) = os.auto_cost_ref { o.push((format!("{} auto-cost", pre), x.to_string())); }
    }

    // services
    for p in &c.dhcp_pools {
        let pre = format!("dhcp pool {}", p.name);
        o.push((pre.clone(), "yes".into()));
        if let Some((n, m)) = p.network { o.push((format!("{} network", pre), format!("{} {}", ip_str(n), ip_str(m)))); }
        if let Some(r) = p.router { o.push((format!("{} default-router", pre), ip_str(r))); }
        if let Some(r) = p.dns { o.push((format!("{} dns", pre), ip_str(r))); }
        if let Some(r) = &p.domain { o.push((format!("{} domain", pre), r.clone())); }
    }
    for (a, z) in &c.dhcp_excluded { o.push((format!("dhcp excluded {}", ip_str(*a)), ip_str(*z))); }
    for (n, a) in &c.acls {
        o.push((format!("acl {}", n), a.entries.iter().map(show::acl_entry_text).collect::<Vec<_>>().join("\n")));
    }
    for p in &c.nat_pools { o.push((format!("nat pool {}", p.name), format!("{} {} {}", ip_str(p.start), ip_str(p.end), ip_str(p.mask)))); }
    for r in &c.nat_rules {
        let tgt = match (&r.pool, &r.iface) { (Some(p), _) => format!("pool {}", p), (None, Some(i)) => format!("interface {}", i), _ => String::new() };
        o.push((format!("nat source list {}", r.acl), if r.overload { format!("{} overload", tgt) } else { tgt }));
    }
    for st in &c.nat_static { o.push((format!("nat static {}", ip_str(st.local)), ip_str(st.global))); }
    o
}

pub fn find_dev(s: &Sim, name: &str) -> Option<usize> {
    (0..s.devs.len()).find(|&i| s.exists(i) && s.dev(i).name().eq_ignore_ascii_case(name.trim()))
}

fn norm(v: &str) -> String { v.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase() }

// Rewrites "if g0/1.10 access vlan" / "ospf 1 passive g0/0" into the canonical interface spelling.
fn canon_field(dev: &Device, f: &str) -> String {
    let toks: Vec<&str> = f.split_whitespace().collect();
    let mut out: Vec<String> = vec![];
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i];
        let prev = out.last().map(|s| s.as_str()).unwrap_or("");
        if prev == "if" || prev == "passive" || prev == "interface" {
            // allow "g0/1" or "gigabitethernet 0/1"
            let (cand, used) = if i + 1 < toks.len() && !t.chars().any(|c| c.is_ascii_digit()) { (format!("{}{}", t, toks[i + 1]), 2) } else { (t.to_string(), 1) };
            if let Some(n) = canon_if(dev, &cand) { out.push(n); i += used; continue; }
        }
        out.push(t.to_ascii_lowercase());
        i += 1;
    }
    out.join(" ")
}
fn canon_if(dev: &Device, s: &str) -> Option<String> {
    let (base, sub) = match s.rsplit_once('.') { Some((a, b)) if b.chars().all(|c| c.is_ascii_digit()) && !b.is_empty() => (a, Some(b)), _ => (s, None) };
    let (t, n) = split_ifname(base)?;
    let name = if let Some(p) = dev.find_port(base) { dev.ports[p].name.clone() } else { format!("{}{}", canonical_type(t), n) };
    Some(match sub { Some(x) => format!("{}.{}", name, x), None => name })
}

pub struct Outcome { pub id: String, pub label: String, pub points: f64, pub ok: bool, pub detail: String }

fn check_field(s: &Sim, c: &J) -> (bool, String) {
    let dname = c.get("device").and_then(|x| x.as_str()).unwrap_or("");
    let Some(d) = find_dev(s, dname) else { return (false, format!("no device named {}", dname)) };
    let dev = s.dev(d);
    let want_f = canon_field(dev, c.get("field").and_then(|x| x.as_str()).unwrap_or(""));
    let fl = fields(s, d);
    let got: Vec<&String> = fl.iter().filter(|(k, _)| canon_field(dev, k) == want_f).map(|(_, v)| v).collect();
    let op = c.get("op").and_then(|x| x.as_str()).unwrap_or(if c.get("expect").is_some() { "eq" } else { "exists" });
    let expect = match c.get("expect") { Some(J::Str(x)) => x.clone(), Some(J::Num(n)) => format!("{}", n), Some(J::Bool(x)) => b(*x), _ => String::new() };
    let first = got.first().map(|x| x.as_str());
    let ok = match op {
        "exists" => !got.is_empty(),
        "absent" => got.is_empty(),
        "eq" => got.iter().any(|g| norm(g) == norm(&expect)),
        "ne" => got.iter().all(|g| norm(g) != norm(&expect)),
        "contains" => got.iter().any(|g| norm(g).contains(&norm(&expect))),
        // every expected line appears, in order (ACL entries)
        "lines" => {
            let want: Vec<String> = expect.split('\n').map(norm).filter(|x| !x.is_empty()).collect();
            got.iter().any(|g| { let have: Vec<String> = g.split('\n').map(norm).collect(); let mut k = 0; for h in &have { if k < want.len() && *h == want[k] { k += 1; } } k == want.len() })
        }
        // value is an address inside expect "a.b.c.d/len"
        "in" => {
            let (net, len) = expect.split_once('/').map(|(a, l)| (parse_ip(a), l.trim().parse::<u8>().ok())).unwrap_or((None, None));
            match (net, len) { (Some(n), Some(l)) if l <= 32 => { let m = len_mask(l); got.iter().any(|g| parse_ip(g).map(|ip| ip & m == n & m).unwrap_or(false)) } _ => false }
        }
        _ => false,
    };
    (ok, match first { Some(v) => format!("{} = {}", want_f, v), None => format!("{} not set", want_f) })
}

fn check_reach(s: &Sim, c: &J) -> (bool, String) {
    let from = c.get("from").and_then(|x| x.as_str()).unwrap_or("");
    let to = c.get("to").and_then(|x| x.as_str()).unwrap_or("");
    let must_fail = c.get("fail").and_then(|x| x.as_bool()).unwrap_or(false);
    let Some(fd) = find_dev(s, from) else { return (false, format!("no device named {}", from)) };
    let ip = match parse_ip(to) {
        Some(ip) => ip,
        None => match find_dev(s, to).and_then(|t| s.dev(t).all_ips().first().map(|x| x.1)) { Some(ip) => ip, None => return (false, format!("{} has no address", to)) },
    };
    let (ok, _) = jobs::reach_warm(s, fd, ip);
    let reached = ok > 0;
    (reached != must_fail, format!("{} -> {}: {}", from, ip_str(ip), if reached { "reachable" } else { "unreachable" }))
}

pub fn grade(s: &Sim, scenario: &str) -> Result<(f64, f64, Vec<Outcome>), String> {
    let j = crate::json::parse(scenario).ok_or("Bad scenario JSON.")?;
    let checks = j.get("checks").and_then(|x| x.as_arr()).ok_or("Scenario has no checks.")?;
    if checks.len() > 500 { return Err("Too many checks.".into()); }
    let mut out = vec![];
    let (mut score, mut max) = (0.0, 0.0);
    for (n, c) in checks.iter().enumerate() {
        let pts = c.get("points").and_then(|x| x.as_f64()).unwrap_or(1.0).clamp(0.0, 1000.0);
        let kind = c.get("kind").and_then(|x| x.as_str()).unwrap_or(if c.get("from").is_some() { "reach" } else { "field" });
        let (ok, detail) = match kind { "reach" => check_reach(s, c), "field" => check_field(s, c), k => (false, format!("unknown check kind {}", k)) };
        max += pts;
        if ok { score += pts; }
        out.push(Outcome {
            id: c.get("id").and_then(|x| x.as_str()).map(|x| x.to_string()).unwrap_or_else(|| format!("c{}", n + 1)),
            label: c.get("label").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            points: pts, ok, detail,
        });
    }
    Ok((score, max, out))
}

pub fn grade_json(s: &Sim, scenario: &str) -> Result<String, String> {
    let (score, max, items) = grade(s, scenario)?;
    let pct = if max > 0.0 { (score / max * 1000.0).round() / 10.0 } else { 0.0 };
    Ok(format!("{{\"score\":{},\"max\":{},\"percent\":{},\"items\":[{}]}}", score, max, pct,
        items.iter().map(|o| format!("{{\"id\":{},\"label\":{},\"points\":{},\"ok\":{},\"detail\":{}}}", json_str(&o.id), json_str(&o.label), o.points, o.ok, json_str(&o.detail))).collect::<Vec<_>>().join(",")))
}

pub fn fields_json(s: &Sim, d: usize) -> String {
    format!("[{}]", fields(s, d).iter().map(|(k, v)| format!("[{},{}]", json_str(k), json_str(v))).collect::<Vec<_>>().join(","))
}
