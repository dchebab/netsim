// Compact text form of a whole network: only what differs from factory defaults.
// Used for "Send to Claude" codes and #lab= share links (the web layer deflates + base64url's it).
//
//   D<id> <kind> <name>          device (kind: r s l p t v = router switch l3switch pc laptop server)
//   <config lines>               only blocks/lines that differ from a fresh device
//   H <dhcp|ip/len> [gw] [dns]   host settings
//   L <a> <port> <b> <port>      cable (short port names)
//   S <startup lines follow until next D/L/#>  (startup-config delta, only if saved)
//   # <free text>                passed through (layout, scenario state)
use crate::device::*;
use crate::sim::*;
use crate::util::*;

const SUBS: &[&str] = &[
    "switchport mode access", "switchport mode trunk", "switchport access vlan ", "switchport trunk native vlan ",
    "switchport trunk allowed vlan ", "switchport port-security", " mac-address sticky", " violation ", " maximum ",
    "spanning-tree portfast", "spanning-tree bpduguard enable", "spanning-tree vlan ", " priority ", "spanning-tree mode rapid-pvst",
    "interface FastEthernet0/", "interface GigabitEthernet0/", "interface Vlan", "encapsulation dot1Q ", "ip address ", "255.255.255.0",
    "255.255.255.", "192.168.", "no shutdown", "shutdown", "description ", "ip default-gateway ", "ip route ", "ip domain-name ",
    "crypto key generate rsa general-keys modulus ", "ip ssh version 2", "username ", " privilege 15", " secret 0 ", " password ",
    "enable secret 0 ", "service password-encryption", "line vty 0 4", "line vty 5 15", "line con 0", " login local", " login",
    " transport input ssh", " exec-timeout ", "banner motd ", "hostname ", "access-list ", " permit ", " deny ", " host ", " any",
    "ip access-group ", "ip dhcp pool ", " network ", " default-router ", " dns-server ", "ip dhcp excluded-address ",
    "router ospf ", " area ", "0.0.0.", "ip helper-address ", "ip nat ", "no ip domain-lookup", "vlan ", " name ",
    "no switchport", "ip routing", "interface range ", "logging synchronous", "spanning-tree ",
];
// single-byte codes: 0x01..0x1F (minus \t \n \r) then 0x7F
fn code(i: usize) -> char {
    let pool: Vec<u8> = (1u8..=31).filter(|b| ![9u8, 10, 13].contains(b)).chain([127u8]).collect();
    if i < pool.len() { pool[i] as char } else { char::from_u32(0xE000 + (i - pool.len()) as u32).unwrap() }
}
pub fn squeeze(s: &str) -> String {
    let mut o = s.to_string();
    for (i, p) in SUBS.iter().enumerate() { o = o.replace(p, &code(i).to_string()); }
    o
}
pub fn unsqueeze(s: &str) -> String {
    let mut o = s.to_string();
    for (i, p) in SUBS.iter().enumerate().rev() { o = o.replace(&code(i).to_string(), p); }
    o
}

fn kind_char(k: Kind) -> char { match k { Kind::Router => 'r', Kind::Switch => 's', Kind::L3Switch => 'l', Kind::Pc => 'p', Kind::Laptop => 't', Kind::Server => 'v' } }
fn char_kind(c: &str) -> Option<Kind> { Some(match c { "r" => Kind::Router, "s" => Kind::Switch, "l" => Kind::L3Switch, "p" => Kind::Pc, "t" => Kind::Laptop, "v" => Kind::Server, _ => return None }) }

// Split a config into blocks: header line + indented children.
fn blocks(cfg: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = vec![];
    for l in cfg.lines() {
        let t = l.trim_end();
        if t.is_empty() || t.trim() == "!" || t == "end" { continue; }
        if t.starts_with(' ') { if let Some(b) = out.last_mut() { b.push(t.to_string()); } continue; }
        out.push(vec![t.to_string()]);
    }
    out
}
pub fn delta_config(full: &str, default: &str) -> String {
    let def = blocks(default);
    let mut o = String::new();
    for b in blocks(full) {
        let same = def.iter().any(|d| *d == b);
        if same { continue; }
        let h = &b[0];
        // boilerplate that replays to nothing useful
        if h.starts_with("version ") || h.starts_with("no service timestamps") || h.starts_with("license udi") || h == "ip cef" || h == "no ipv6 cef" || h == "ip classless" || h.starts_with("ip flow-export") || h == "spanning-tree extend system-id" || h == "no service password-encryption" { continue; }
        for l in b { o.push_str(&l); o.push('\n'); }
    }
    o
}

fn default_config(sim: &Sim, d: usize) -> String {
    let dev = sim.dev(d);
    let mut tmp = Sim::new();
    let id = tmp.add_device(dev.kind, dev.name()).unwrap();
    crate::show::running_config(&tmp, id, true)
}

pub fn export(sim: &Sim) -> String {
    let mut o = String::new();
    for dev in sim.devs.iter().flatten() {
        o.push_str(&format!("D{} {} {}\n", dev.id, kind_char(dev.kind), dev.name()));
        if dev.kind.is_ios() {
            let def = default_config(sim, dev.id);
            o.push_str(&delta_config(&crate::show::running_config(sim, dev.id, true), &def).lines().filter(|l| !l.starts_with("hostname ")).map(|l| format!("{}\n", l)).collect::<String>());
            if let Some(st) = &dev.startup {
                let run = crate::show::running_config(sim, dev.id, true);
                if *st != run { o.push_str("S\n"); o.push_str(&delta_config(st, &def)); o.push_str("E\n"); } else { o.push_str("W\n"); }
            }
        } else {
            let h = &dev.host;
            if h.dhcp { o.push_str("H dhcp\n"); }
            else if h.ip != 0 {
                o.push_str(&format!("H {}/{}", ip_str(h.ip), mask_len(h.mask).unwrap_or(24)));
                if h.gw != 0 || h.dns != 0 { o.push_str(&format!(" {}", ip_str(h.gw))); }
                if h.dns != 0 { o.push_str(&format!(" {}", ip_str(h.dns))); }
                o.push('\n');
            }
        }
    }
    for dev in sim.devs.iter().flatten() {
        for p in &dev.ports {
            if let Some((pd, pp)) = p.peer {
                if (dev.id, &p.name) < (pd, &sim.dev(pd).ports[pp].name) {
                    o.push_str(&format!("L {} {} {} {}\n", dev.id, short_name2(&p.name).replace("Gig", "Gi"), pd, short_name2(&sim.dev(pd).ports[pp].name)));
                }
            }
        }
    }
    squeeze(&o)
}

pub fn import(text: &str) -> Result<Sim, String> {
    let text = unsqueeze(text);
    let mut n = Sim::new();
    let mut cur: Option<usize> = None;
    let mut cfg = String::new();
    let mut startup: Option<String> = None;
    let mut in_startup = false;
    let mut saved_same = false;
    let flush = |n: &mut Sim, cur: Option<usize>, cfg: &mut String, startup: &mut Option<String>, saved_same: &mut bool| {
        if let Some(id) = cur {
            if !cfg.is_empty() { crate::cmds::apply_config(n, id, cfg); }
            if *saved_same { let r = crate::show::running_config(n, id, true); n.devm(id).startup = Some(r); }
            if let Some(s) = startup.take() {
                // replay startup delta on a scratch copy to get its full text
                let mut t = Sim::new();
                let k = n.dev(id).kind; let nm = n.dev(id).name().to_string();
                let tid = t.add_device(k, &nm).unwrap();
                crate::cmds::apply_config(&mut t, tid, &s);
                n.devm(id).startup = Some(crate::show::running_config(&t, tid, true));
            }
            n.devm(id).config_changed = false;
        }
        cfg.clear(); *saved_same = false;
    };
    for line in text.lines() {
        if in_startup {
            if line == "E" { in_startup = false; continue; }
            startup.get_or_insert_with(String::new).push_str(line);
            startup.as_mut().unwrap().push('\n');
            continue;
        }
        if let Some(rest) = line.strip_prefix('D') {
            flush(&mut n, cur, &mut cfg, &mut startup, &mut saved_same);
            let mut it = rest.splitn(3, ' ');
            let id: usize = it.next().and_then(|x| x.parse().ok()).ok_or("bad device line")?;
            let k = it.next().and_then(char_kind).ok_or("bad device kind")?;
            let name = it.next().unwrap_or("").to_string();
            if id > 1000 { return Err("device id too large".into()); }
            while n.devs.len() < id { n.devs.push(None); n.consoles.push(crate::cli::Console::new(n.consoles.len(), Kind::Pc)); }
            let nid = n.add_device(k, &name)?;
            cur = Some(nid);
            continue;
        }
        if line == "S" { in_startup = true; continue; }
        if line == "W" { saved_same = true; continue; }
        if line.starts_with('#') { continue; }
        if let Some(rest) = line.strip_prefix("H ") {
            let Some(id) = cur else { continue };
            let t: Vec<&str> = rest.split_whitespace().collect();
            if t.first() == Some(&"dhcp") { n.devm(id).host.dhcp = true; continue; }
            if let Some((ip, len)) = t.first().and_then(|x| x.split_once('/')) {
                let h = &mut n.devm(id).host;
                h.ip = parse_ip(ip).unwrap_or(0); h.mask = len_mask(len.parse().unwrap_or(24));
                h.gw = t.get(1).and_then(|x| parse_ip(x)).unwrap_or(0);
                h.dns = t.get(2).and_then(|x| parse_ip(x)).unwrap_or(0);
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("L ") {
            if cur.is_some() { flush(&mut n, cur, &mut cfg, &mut startup, &mut saved_same); cur = None; }
            let t: Vec<&str> = rest.split_whitespace().collect();
            if t.len() != 4 { continue; }
            let (a, b): (usize, usize) = (t[0].parse().map_err(|_| "bad link")?, t[2].parse().map_err(|_| "bad link")?);
            if !n.exists(a) || !n.exists(b) { continue; }
            if let (Some(ia), Some(ib)) = (n.dev(a).find_port(t[1]), n.dev(b).find_port(t[3])) { n.quiet = true; let _ = n.connect(a, ia, b, ib); n.quiet = false; }
            continue;
        }
        if cur.is_some() { cfg.push_str(line); cfg.push('\n'); }
    }
    flush(&mut n, cur, &mut cfg, &mut startup, &mut saved_same);
    for c in n.consoles.iter_mut() { c.out.clear(); if !c.host { c.out = "\n\nPress RETURN to get started!\n\n\n".into(); } }
    let dh: Vec<usize> = n.devs.iter().flatten().filter(|d| d.kind.is_host() && d.host.dhcp).map(|d| d.id).collect();
    for id in dh { crate::l3::dhcp_client_start(&mut n, id); }
    Ok(n)
}
