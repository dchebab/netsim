// Layer 3: IPv4 receive/forward/originate, ARP, routing table, ICMP, DHCP, ACLs, NAT, TCP handshakes.
use crate::device::*;
use crate::net::*;
use crate::sim::*;
use crate::util::*;

#[derive(Clone, Debug)]
pub struct Route { pub net: u32, pub mask: u32, pub code: &'static str, pub ad: u8, pub metric: u32, pub nh: Option<u32>, pub iface: Option<IfRef> }

pub fn connected_routes(sim: &Sim, d: usize) -> Vec<Route> {
    let dev = sim.dev(d);
    let mut v = vec![];
    for (r, ip, m) in dev.all_ips() {
        if !dev.l3_up(r) { continue; }
        v.push(Route { net: ip & m, mask: m, code: "C", ad: 0, metric: 0, nh: None, iface: Some(r) });
        if m != u32::MAX { v.push(Route { net: ip, mask: u32::MAX, code: "L", ad: 0, metric: 0, nh: None, iface: Some(r) }); }
    }
    v
}

// Full routing table (IOS routing devices).
pub fn route_table(sim: &Sim, d: usize) -> Vec<Route> {
    let dev = sim.dev(d);
    let mut table = connected_routes(sim, d);
    let conn = table.clone();
    for s in &dev.cfg.routes {
        let iface = s.iface.as_ref().and_then(|n| find_l3_by_name(dev, n));
        if s.iface.is_some() && iface.map_or(true, |r| !dev.l3_up(r)) { continue; }
        if let Some(nh) = s.nh {
            // next hop must be resolvable through a connected route (one level of recursion is enough here)
            let ok = conn.iter().any(|c| c.code == "C" && nh & c.mask == c.net) || table.iter().any(|c| c.code == "S" && nh & c.mask == c.net && c.mask != 0);
            if !ok && iface.is_none() { continue; }
        }
        let code = if s.net == 0 && s.mask == 0 { "S*" } else { "S" };
        // a better AD route for the same prefix wins
        if table.iter().any(|r| r.net == s.net && r.mask == s.mask && r.ad < s.ad) { continue; }
        table.retain(|r| !(r.net == s.net && r.mask == s.mask && r.ad > s.ad));
        table.push(Route { net: s.net, mask: s.mask, code, ad: s.ad, metric: 0, nh: s.nh, iface });
    }
    for r in crate::ospf::ospf_routes(sim, d) {
        if table.iter().any(|x| x.net == r.net && x.mask == r.mask && x.ad <= r.ad) { continue; }
        table.retain(|x| !(x.net == r.net && x.mask == r.mask && x.ad > r.ad));
        table.push(r);
    }
    table
}

pub fn find_l3_by_name(dev: &Device, name: &str) -> Option<IfRef> {
    let n = name.trim();
    let (t, num) = split_ifname(n)?;
    match t {
        "vlan" => num.parse().ok().map(IfRef::Svi),
        "loopback" => num.parse().ok().map(IfRef::Loop),
        _ => {
            if let Some((base, sub)) = num.split_once('.') {
                let p = dev.find_port(&format!("{}{}", t, base))?;
                let sn: u32 = sub.parse().ok()?;
                dev.subifs.iter().position(|s| s.parent == p && s.num == sn).map(IfRef::Sub)
            } else { dev.find_port(&format!("{}{}", t, num)).map(IfRef::Port) }
        }
    }
}

// Where does a packet to `dst` go from device d? Returns (out iface, next-hop IP).
pub fn lookup(sim: &Sim, d: usize, dst: u32) -> Option<(IfRef, u32)> {
    let dev = sim.dev(d);
    if dev.kind.is_host() {
        let h = &dev.host;
        if h.ip == 0 { return None; }
        if dst == 0xffffffff { return Some((IfRef::Port(0), dst)); }
        if dst & h.mask == h.ip & h.mask { return Some((IfRef::Port(0), dst)); }
        if h.gw == 0 { return None; }
        return Some((IfRef::Port(0), h.gw));
    }
    if !dev.routes_enabled() {
        // L2 switch management plane: connected SVI or default gateway
        for (r, ip, m) in dev.all_ips() { if dev.l3_up(r) && dst & m == ip & m { return Some((r, dst)); } }
        let gw = dev.cfg.default_gateway?;
        for (r, ip, m) in dev.all_ips() { if dev.l3_up(r) && gw & m == ip & m { return Some((r, gw)); } }
        return None;
    }
    let table = route_table(sim, d);
    resolve(&table, dst, 0)
}
fn resolve(table: &[Route], dst: u32, depth: u8) -> Option<(IfRef, u32)> {
    if depth > 4 { return None; }
    let r = table.iter().filter(|r| dst & r.mask == r.net && r.code != "L").max_by_key(|r| (r.mask.count_ones(), std::cmp::Reverse(r.ad)))?;
    match (r.iface, r.nh) {
        (Some(i), Some(nh)) => Some((i, nh)),
        (Some(i), None) => Some((i, dst)),
        (None, Some(nh)) => { let (i, _) = resolve(table, nh, depth + 1)?; Some((i, nh)) }
        _ => None,
    }
}

pub fn iface_ip(dev: &Device, r: IfRef) -> Option<(u32, u32)> {
    if dev.kind.is_host() { return if dev.host.ip != 0 { Some((dev.host.ip, dev.host.mask)) } else { None }; }
    dev.l3(r).and_then(|l| l.ip)
}

// ---------------- receive ----------------
pub fn l3_receive(sim: &mut Sim, d: usize, iface: IfRef, f: Frame) {
    match f.payload {
        Payload::Arp(a) => arp_receive(sim, d, iface, a),
        Payload::Ip(mut ip) => {
            let dev = sim.dev(d);
            // inbound ACL
            if let Some(acl) = dev.l3(iface).and_then(|l| l.acl_in.clone()) {
                if dev.kind.is_ios() && !acl_check(sim, d, &acl, &ip) {
                    send_unreach(sim, d, iface, &ip, 13);
                    return;
                }
            }
            // NAT outside -> inside (destination translation)
            if sim.dev(d).kind.is_ios() && sim.dev(d).l3(iface).map_or(false, |l| l.nat == 2) {
                crate::l3::nat_in(sim, d, &mut ip);
            }
            let dev = sim.dev(d);
            let bcast = ip.dst == 0xffffffff || iface_ip(dev, iface).map_or(false, |(a, m)| m != u32::MAX && ip.dst == (a & m) | !m);
            if dev.owns_ip(ip.dst).is_some() || bcast {
                // DHCP relay: client broadcasts arriving on an interface with helper addresses
                if bcast && dev.kind.is_ios() {
                    if let L4::Udp(Udp::Dhcp(dh)) = &ip.l4 {
                        if dh.op == 1 || dh.op == 3 {
                            let helpers = dev.l3(iface).map(|l| l.helpers.clone()).unwrap_or_default();
                            if !helpers.is_empty() {
                                let gi = iface_ip(dev, iface).map(|x| x.0).unwrap_or(0);
                                for h in helpers {
                                    let mut dh2 = dh.clone();
                                    dh2.giaddr = gi;
                                    originate(sim, d, Some(gi), h, 255, L4::Udp(Udp::Dhcp(dh2)));
                                }
                                return;
                            }
                        }
                    }
                }
                local_deliver(sim, d, iface, ip);
            } else if dev.routes_enabled() {
                forward(sim, d, iface, ip);
            }
        }
        _ => {}
    }
}

fn arp_receive(sim: &mut Sim, d: usize, iface: IfRef, a: Arp) {
    let now = sim.now;
    let dev = sim.dev(d);
    let my = iface_ip(dev, iface);
    let for_me = my.map_or(false, |(ip, _)| ip == a.tip) || (dev.kind.is_ios() && dev.l3(iface).map_or(false, |l| l.secondary.iter().any(|s| s.0 == a.tip)));
    // proxy ARP (IOS default): answer for addresses we route out a different interface
    let proxy = !for_me && a.op == 1 && dev.routes_enabled() && !dev.l3(iface).map_or(false, |l| l.extra.iter().any(|x| x == "no ip proxy-arp")) && my.map_or(false, |(ip, m)| a.sip & m == ip & m && a.tip & m != ip & m)
        && lookup(sim, d, a.tip).map_or(false, |(oi, _)| oi != iface);
    // learn/refresh sender
    {
        let dm = sim.devm(d);
        if let Some(e) = dm.arp.iter_mut().find(|e| e.ip == a.sip) { e.mac = a.smac; e.iface = iface; e.t = now; }
        else if for_me && a.sip != 0 { dm.arp.push(ArpEntry { ip: a.sip, mac: a.smac, iface, t: now }); }
    }
    if a.op == 1 && (for_me || proxy) {
        let mac = sim.dev(d).if_mac(iface);
        let rep = Arp { op: 2, smac: mac, sip: a.tip, tmac: a.smac, tip: a.sip };
        emit(sim, d, iface, Frame { src: mac, dst: a.smac, vlan: None, payload: Payload::Arp(rep) });
    }
    if a.op == 2 && for_me {
        let dm = sim.devm(d);
        if !dm.arp.iter().any(|e| e.ip == a.sip) { dm.arp.push(ArpEntry { ip: a.sip, mac: a.smac, iface, t: now }); }
    }
    // flush packets waiting for this address
    let waiting: Vec<(u32, IfRef, Option<Ipv4>, u64)> = { let dm = sim.devm(d); let (w, keep): (Vec<_>, Vec<_>) = dm.pending.drain(..).partition(|p| p.0 == a.sip); dm.pending = keep; w };
    for (nh, ifr, pkt, _) in waiting { if let Some(pkt) = pkt { send_ip(sim, d, ifr, nh, pkt); } }
}

// Put a frame on the wire from an L3 interface.
pub fn emit(sim: &mut Sim, d: usize, iface: IfRef, mut f: Frame) {
    match iface {
        IfRef::Port(p) => { f.vlan = None; sim.tx(d, p, f); }
        IfRef::Sub(i) => {
            let s = sim.dev(d).subifs[i].clone();
            f.vlan = if s.native { None } else { s.encap };
            if s.encap.is_none() { return; }
            sim.tx(d, s.parent, f);
        }
        IfRef::Svi(v) => sim.l2_forward(d, None, v, f),
        IfRef::Loop(_) => {}
    }
}

pub fn send_ip(sim: &mut Sim, d: usize, iface: IfRef, nh: u32, pkt: Ipv4) {
    let dev = sim.dev(d);
    if !dev.l3_up(iface) && !dev.kind.is_host() { return; }
    if dev.kind.is_host() && !dev.ports[0].link_up { return; }
    let src_mac = dev.if_mac(iface);
    let dst_mac = if nh == 0xffffffff || iface_ip(dev, iface).map_or(false, |(a, m)| m != u32::MAX && nh == (a & m) | !m) { Some(BCAST) }
        else { dev.arp.iter().find(|e| e.ip == nh).map(|e| e.mac) };
    match dst_mac {
        Some(m) => emit(sim, d, iface, Frame { src: src_mac, dst: m, vlan: None, payload: Payload::Ip(pkt) }),
        None => {
            let now = sim.now;
            let host = dev.kind.is_host();
            let outstanding = dev.pending.iter().any(|p| p.0 == nh && now.saturating_sub(p.3) < SEC);
            // IOS drops the packet that triggered ARP (the classic ".!!!!"); hosts queue it.
            sim.devm(d).pending.push((nh, iface, if host { Some(pkt) } else { None }, now));
            if !outstanding {
                let sip = iface_ip(sim.dev(d), iface).map(|x| x.0).unwrap_or(0);
                let a = Arp { op: 1, smac: src_mac, sip, tmac: [0; 6], tip: nh };
                emit(sim, d, iface, Frame { src: src_mac, dst: BCAST, vlan: None, payload: Payload::Arp(a) });
            }
        }
    }
}

// Originate a packet from this device (ping, replies, DHCP, TCP).
pub fn originate(sim: &mut Sim, d: usize, src: Option<u32>, dst: u32, ttl: u8, l4: L4) {
    if sim.dev(d).owns_ip(dst).is_some() {
        let iface = sim.dev(d).owns_ip(dst).unwrap();
        let pkt = Ipv4 { src: src.unwrap_or(dst), dst, ttl, l4 };
        local_deliver(sim, d, iface, pkt);
        return;
    }
    let Some((iface, nh)) = lookup(sim, d, dst) else {
        if let L4::Icmp(Icmp::EchoReq { id, seq }) = l4 { crate::jobs::no_route(sim, d, id, seq); }
        return;
    };
    let s = src.unwrap_or_else(|| iface_ip(sim.dev(d), iface).map(|x| x.0).unwrap_or(0));
    let mut pkt = Ipv4 { src: s, dst, ttl, l4 };
    if sim.dev(d).kind.is_ios() && sim.dev(d).l3(iface).map_or(false, |l| l.nat == 2) {
        // router-originated traffic is not translated
        let _ = &mut pkt;
    }
    send_ip(sim, d, iface, nh, pkt);
}

fn forward(sim: &mut Sim, d: usize, in_if: IfRef, mut ip: Ipv4) {
    if ip.ttl <= 1 {
        let src = iface_ip(sim.dev(d), in_if).map(|x| x.0);
        let orig = Box::new(ip.clone());
        originate(sim, d, src, ip.src, 255, L4::Icmp(Icmp::TimeExceeded { orig }));
        return;
    }
    let Some((oif, nh)) = lookup(sim, d, ip.dst) else { send_unreach(sim, d, in_if, &ip, 1); return };
    if oif == in_if && nh == ip.dst && matches!(in_if, IfRef::Svi(_)) { /* same-subnet hairpin: still forward */ }
    if let Some(acl) = sim.dev(d).l3(oif).and_then(|l| l.acl_out.clone()) {
        if !acl_check(sim, d, &acl, &ip) { send_unreach(sim, d, in_if, &ip, 13); return; }
    }
    // NAT inside -> outside
    let in_nat = sim.dev(d).l3(in_if).map_or(0, |l| l.nat);
    let out_nat = sim.dev(d).l3(oif).map_or(0, |l| l.nat);
    if in_nat == 1 && out_nat == 2 && !nat_out(sim, d, oif, &mut ip) { return; }
    ip.ttl -= 1;
    send_ip(sim, d, oif, nh, ip);
}

fn send_unreach(sim: &mut Sim, d: usize, in_if: IfRef, ip: &Ipv4, code: u8) {
    if let L4::Icmp(Icmp::Unreach { .. }) | L4::Icmp(Icmp::TimeExceeded { .. }) = ip.l4 { return; }
    if ip.src == 0 { return; }
    let src = iface_ip(sim.dev(d), in_if).map(|x| x.0);
    originate(sim, d, src, ip.src, 255, L4::Icmp(Icmp::Unreach { code, orig: Box::new(ip.clone()) }));
}

fn local_deliver(sim: &mut Sim, d: usize, iface: IfRef, ip: Ipv4) {
    let host = sim.dev(d).kind.is_host();
    let ttl0 = if host { 128 } else { 255 };
    match &ip.l4 {
        L4::Icmp(Icmp::EchoReq { id, seq }) => {
            if ip.dst == 0xffffffff { return; }
            let me = if sim.dev(d).owns_ip(ip.dst).is_some() { ip.dst } else { iface_ip(sim.dev(d), iface).map(|x| x.0).unwrap_or(ip.dst) };
            originate(sim, d, Some(me), ip.src, ttl0, L4::Icmp(Icmp::EchoRep { id: *id, seq: *seq }));
        }
        L4::Icmp(_) => crate::jobs::icmp_in(sim, d, ip),
        L4::Udp(Udp::Dhcp(dh)) => {
            let dh = dh.clone();
            if host { dhcp_client_rx(sim, d, dh); }
            else if dh.op == 1 || dh.op == 3 || dh.op == 7 { dhcp_server_rx(sim, d, iface, dh); }
            else if dh.giaddr != 0 && sim.dev(d).owns_ip(dh.giaddr).is_some() {
                // relay agent: send the server's reply back onto the client's segment
                if let Some(r) = sim.dev(d).owns_ip(dh.giaddr) {
                    let mut pkt = Ipv4 { src: dh.giaddr, dst: 0xffffffff, ttl: 255, l4: L4::Udp(Udp::Dhcp(dh.clone())) };
                    pkt.ttl = 255;
                    let mac = sim.dev(d).if_mac(r);
                    emit(sim, d, r, Frame { src: mac, dst: BCAST, vlan: None, payload: Payload::Ip(pkt) });
                }
            }
        }
        L4::Udp(Udp::Other { .. }) => {
            if ip.dst != 0xffffffff { send_unreach(sim, d, iface, &ip, 3); }
        }
        L4::Tcp(t) => {
            let t = t.clone();
            if t.flags & SYN != 0 && t.flags & ACK == 0 { tcp_listen(sim, d, ip.src, ip.dst, t); }
            else { crate::jobs::tcp_in(sim, d, ip.src, t); }
        }
    }
}

// ---------------- TCP servers (SSH 22, Telnet 23) ----------------
fn tcp_listen(sim: &mut Sim, d: usize, from: u32, to: u32, t: Tcp) {
    let dev = sim.dev(d);
    let ok = dev.kind.is_ios() && match t.dport {
        22 => dev.cfg.rsa_bits.is_some() && vty_allows(dev, "ssh") && vty_acl_ok(sim, d, from),
        23 => vty_allows(dev, "telnet") && vty_acl_ok(sim, d, from),
        _ => false,
    };
    let flags = if ok { SYN | ACK } else { RST | ACK };
    originate(sim, d, Some(to), from, 255, L4::Tcp(Tcp { sport: t.dport, dport: t.sport, flags, conn: t.conn, data: String::new() }));
}
pub fn vty_allows(dev: &Device, proto: &str) -> bool {
    let t = dev.cfg.vty[0].transport.clone().unwrap_or_else(|| "all".into());
    t == "all" || t.split_whitespace().any(|x| x == proto)
}
fn vty_acl_ok(sim: &mut Sim, d: usize, from: u32) -> bool {
    let Some(name) = sim.dev(d).cfg.vty[0].access_class.clone() else { return true };
    let probe = Ipv4 { src: from, dst: 0, ttl: 1, l4: L4::Tcp(Tcp { sport: 0, dport: 22, flags: SYN, conn: 0, data: String::new() }) };
    acl_check(sim, d, &name, &probe)
}

// ---------------- ACLs ----------------
fn wc_match(addr: u32, (a, w): (u32, u32)) -> bool { (addr & !w) == (a & !w) }
fn port_match(m: &PortMatch, p: u16) -> bool {
    match m { PortMatch::Any => true, PortMatch::Eq(x) => p == *x, PortMatch::Neq(x) => p != *x, PortMatch::Gt(x) => p > *x, PortMatch::Lt(x) => p < *x, PortMatch::Range(a, b) => p >= *a && p <= *b }
}
pub fn acl_check(sim: &mut Sim, d: usize, name: &str, ip: &Ipv4) -> bool {
    let dev = sim.devm(d);
    let Some(acl) = dev.cfg.acls.get_mut(name) else { return true }; // undefined ACL permits all
    let (sp, dp) = ip.ports();
    for e in acl.entries.iter_mut() {
        if e.remark.is_some() { continue; }
        let proto_ok = match e.proto { AclProto::Ip => true, AclProto::Icmp => matches!(ip.l4, L4::Icmp(_)), AclProto::Tcp => matches!(ip.l4, L4::Tcp(_)), AclProto::Udp => matches!(ip.l4, L4::Udp(_)) };
        if !proto_ok || !wc_match(ip.src, e.src) { continue; }
        if e.extended {
            if !wc_match(ip.dst, e.dst) || !port_match(&e.sport, sp) || !port_match(&e.dport, dp) { continue; }
            if e.established { if let L4::Tcp(t) = &ip.l4 { if t.flags & (ACK | RST) == 0 { continue; } } else { continue; } }
            if let (Some(ty), L4::Icmp(ic)) = (&e.icmp_type, &ip.l4) {
                let m = match (ty.as_str(), ic) { ("echo", Icmp::EchoReq { .. }) | ("echo-reply", Icmp::EchoRep { .. }) | ("unreachable", Icmp::Unreach { .. }) | ("time-exceeded", Icmp::TimeExceeded { .. }) => true, _ => false };
                if !m { continue; }
            }
        }
        e.hits += 1;
        return e.permit;
    }
    false
}

// ---------------- NAT ----------------
fn nat_out(sim: &mut Sim, d: usize, oif: IfRef, ip: &mut Ipv4) -> bool {
    let now = sim.now;
    if let Some(s) = sim.dev(d).cfg.nat_static.iter().find(|s| s.local == ip.src).cloned() {
        ip.src = s.global;
        return true;
    }
    let rules = sim.dev(d).cfg.nat_rules.clone();
    for r in rules {
        let probe = ip.clone();
        if !sim.dev(d).cfg.acls.contains_key(&r.acl) || !acl_check(sim, d, &r.acl, &probe) { continue; }
        let global = if let Some(pn) = &r.pool {
            let Some(pool) = sim.dev(d).cfg.nat_pools.iter().find(|p| &p.name == pn).cloned() else { return false };
            if r.overload { pool.start } else {
                // first free address in the pool
                let used: Vec<u32> = sim.dev(d).nat_table.iter().filter(|e| e.0 != ip.src).map(|e| e.2).collect();
                match (pool.start..=pool.end).find(|a| !used.contains(a)) { Some(a) => a, None => return false }
            }
        } else { match iface_ip(sim.dev(d), oif) { Some((a, _)) => a, None => return false } };
        let lport = nat_port(ip);
        let gport = if r.overload { lport } else { lport };
        let dm = sim.devm(d);
        if let Some(e) = dm.nat_table.iter_mut().find(|e| e.0 == ip.src && e.1 == lport) { e.4 = now; }
        else { dm.nat_table.push((ip.src, lport, global, gport, now)); }
        ip.src = global;
        return true;
    }
    true // not matched: forwarded untranslated
}
pub fn nat_in(sim: &mut Sim, d: usize, ip: &mut Ipv4) {
    if let Some(s) = sim.dev(d).cfg.nat_static.iter().find(|s| s.global == ip.dst) { ip.dst = s.local; return; }
    let p = nat_reply_port(ip);
    if let Some(e) = sim.dev(d).nat_table.iter().find(|e| e.2 == ip.dst && e.3 == p) { ip.dst = e.0; }
}
fn nat_port(ip: &Ipv4) -> u16 {
    match &ip.l4 { L4::Icmp(Icmp::EchoReq { id, .. }) => *id, L4::Tcp(t) => t.sport, L4::Udp(Udp::Other { sport, .. }) => *sport, _ => 0 }
}
fn nat_reply_port(ip: &Ipv4) -> u16 {
    match &ip.l4 { L4::Icmp(Icmp::EchoRep { id, .. }) => *id, L4::Tcp(t) => t.dport, L4::Udp(Udp::Other { dport, .. }) => *dport,
        L4::Icmp(Icmp::Unreach { orig, .. }) | L4::Icmp(Icmp::TimeExceeded { orig }) => nat_port(orig), _ => 0 }
}

// ---------------- DHCP ----------------
pub fn dhcp_client_start(sim: &mut Sim, d: usize) {
    let xid = (sim.rng.next() & 0xffffffff) as u32;
    {
        let dm = sim.devm(d);
        dm.host.xid = xid;
        dm.host.ip = 0; dm.host.mask = 0; dm.host.gw = 0; dm.host.dns = 0;
        dm.host.dhcp_status = "Requesting IP Address...".into();
    }
    crate::jobs::start_dhcp(sim, d);
    dhcp_send(sim, d, 1, 0, 0);
}
pub fn dhcp_send(sim: &mut Sim, d: usize, op: u8, requested: u32, server: u32) {
    let dev = sim.dev(d);
    let mac = dev.ports[0].mac;
    let dh = Dhcp { op, xid: dev.host.xid, chaddr: mac, ciaddr: 0, yiaddr: 0, giaddr: 0, server, requested, mask: 0, router: 0, dns: 0, lease: 0, domain: String::new() };
    let pkt = Ipv4 { src: 0, dst: 0xffffffff, ttl: 128, l4: L4::Udp(Udp::Dhcp(dh)) };
    emit(sim, d, IfRef::Port(0), Frame { src: mac, dst: BCAST, vlan: None, payload: Payload::Ip(pkt) });
}
fn dhcp_client_rx(sim: &mut Sim, d: usize, dh: Dhcp) {
    let dev = sim.dev(d);
    if !dev.host.dhcp || dh.xid != dev.host.xid || dh.chaddr != dev.ports[0].mac { return; }
    match dh.op {
        2 => { if dev.host.ip == 0 && !dev.host.dhcp_status.starts_with("DHCP request successful") { dhcp_send(sim, d, 3, dh.yiaddr, dh.server); } }
        5 => {
            let dm = sim.devm(d);
            dm.host.ip = dh.yiaddr; dm.host.mask = dh.mask; dm.host.gw = dh.router; dm.host.dns = dh.dns;
            dm.host.dhcp_status = "DHCP request successful.".into();
            crate::jobs::stop_dhcp(sim, d);
        }
        6 => { sim.devm(d).host.dhcp_status = "DHCP failed.".into(); }
        _ => {}
    }
}
fn dhcp_server_rx(sim: &mut Sim, d: usize, iface: IfRef, dh: Dhcp) {
    let dev = sim.dev(d);
    if dev.cfg.dhcp_pools.is_empty() { return; }
    let link_ip = if dh.giaddr != 0 { dh.giaddr } else { match iface_ip(dev, iface) { Some((a, _)) => a, None => return } };
    let Some(pool) = dev.cfg.dhcp_pools.iter().find(|p| p.network.map_or(false, |(n, m)| link_ip & m == n & m)).cloned() else { return };
    let (net, mask) = pool.network.unwrap();
    let server_ip = iface_ip(dev, iface).map(|x| x.0).unwrap_or(0);
    if dh.op == 7 { sim.devm(d).dhcp_bindings.retain(|b| b.mac != dh.chaddr); return; }
    let existing = dev.dhcp_bindings.iter().find(|b| b.mac == dh.chaddr && b.ip & mask == net & mask).map(|b| b.ip);
    let ip = match existing {
        Some(ip) => ip,
        None => {
            let excluded = |a: u32| dev.cfg.dhcp_excluded.iter().any(|(lo, hi)| a >= *lo && a <= *hi);
            let used = |a: u32| dev.dhcp_bindings.iter().any(|b| b.ip == a) || sim.devs.iter().flatten().any(|x| x.owns_ip(a).is_some());
            let first = (net & mask) + 1;
            let last = ((net & mask) | !mask).saturating_sub(1);
            match (first..=last).find(|a| !excluded(*a) && !used(*a)) { Some(a) => a, None => return }
        }
    };
    let op = if dh.op == 1 { 2 } else {
        if dh.requested != 0 && dh.requested != ip { 6 } else { 5 }
    };
    if op == 5 {
        let pool_name = pool.name.clone();
        let dm = sim.devm(d);
        if !dm.dhcp_bindings.iter().any(|b| b.mac == dh.chaddr && b.ip == ip) { dm.dhcp_bindings.push(DhcpBinding { ip, mac: dh.chaddr, pool: pool_name }); }
    }
    let rep = Dhcp { op, xid: dh.xid, chaddr: dh.chaddr, ciaddr: 0, yiaddr: ip, giaddr: dh.giaddr, server: server_ip, requested: 0, mask, router: pool.router.unwrap_or(0), dns: pool.dns.unwrap_or(0), lease: pool.lease_days * 86400, domain: pool.domain.clone().unwrap_or_default() };
    if dh.giaddr != 0 {
        originate(sim, d, Some(server_ip), dh.giaddr, 255, L4::Udp(Udp::Dhcp(rep)));
    } else {
        let mac = sim.dev(d).if_mac(iface);
        let pkt = Ipv4 { src: server_ip, dst: 0xffffffff, ttl: 255, l4: L4::Udp(Udp::Dhcp(rep)) };
        emit(sim, d, iface, Frame { src: mac, dst: BCAST, vlan: None, payload: Payload::Ip(pkt) });
    }
}
