// OSPF (computed): adjacencies between routers whose OSPF-enabled interfaces share a working
// broadcast domain, then Dijkstra for routes. Not packet-level, but the results (neighbors,
// routes, router IDs, passive interfaces, costs, default-information originate) match IOS.
use crate::device::*;
use crate::l3::Route;
use crate::sim::*;
use crate::util::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Adj { pub dev: usize, pub iface: IfRef, pub nbr: usize, pub nbr_iface: IfRef, pub nbr_ip: u32, pub nbr_rid: u32, pub area: u32 }

// L3 endpoints reachable at layer 2 from (dev, iface), excluding itself.
pub fn l2_domain(sim: &Sim, d: usize, iface: IfRef) -> Vec<(usize, IfRef)> {
    let dev = sim.dev(d);
    if !dev.l3_up(iface) && !dev.kind.is_host() { return vec![]; }
    // starting points: (device, port, vlan-tag on the wire)
    let mut starts: Vec<(usize, usize, Option<u16>)> = vec![];
    match iface {
        IfRef::Port(p) => starts.push((d, p, None)),
        IfRef::Sub(i) => { let s = &dev.subifs[i]; if let Some(v) = s.encap { starts.push((d, s.parent, if s.native { None } else { Some(v) })); } }
        IfRef::Svi(v) => {
            // traverse from the switch itself in this VLAN
            let mut out = vec![];
            let mut seen = vec![];
            walk_switch(sim, d, None, v, &mut seen, &mut out);
            out.retain(|x| *x != (d, iface));
            return out;
        }
        IfRef::Loop(_) => return vec![],
    }
    let mut out = vec![];
    let mut seen: Vec<(usize, u16)> = vec![];
    for (sd, sp, tag) in starts {
        let port = &sim.dev(sd).ports[sp];
        if !port.link_up { continue; }
        let (pd, pp) = port.peer.unwrap();
        arrive(sim, pd, pp, tag, &mut seen, &mut out);
    }
    out.retain(|x| *x != (d, iface));
    out
}
fn arrive(sim: &Sim, d: usize, p: usize, tag: Option<u16>, seen: &mut Vec<(usize, u16)>, out: &mut Vec<(usize, IfRef)>) {
    let dev = sim.dev(d);
    let port = &dev.ports[p];
    if dev.kind.is_switch() && port.switchport {
        let vlan = if port.oper_trunk { tag.unwrap_or(port.native) } else { if tag.is_some() { return; } port.access_vlan };
        if !sim.port_vlans(d, p).contains(&vlan) || sim.stp_state(d, p, vlan) != StpState::Forwarding { return; }
        walk_switch(sim, d, Some(p), vlan, seen, out);
    } else if dev.kind.is_host() {
        if tag.is_none() { out.push((d, IfRef::Port(0))); }
    } else {
        // routed port
        let r = match tag {
            Some(v) => dev.subifs.iter().position(|s| s.parent == p && s.encap == Some(v) && !s.native).map(IfRef::Sub),
            None => dev.subifs.iter().position(|s| s.parent == p && s.native).map(IfRef::Sub).or(Some(IfRef::Port(p))),
        };
        if let Some(r) = r { if dev.l3_up(r) { out.push((d, r)); } }
    }
}
fn walk_switch(sim: &Sim, d: usize, ingress: Option<usize>, vlan: u16, seen: &mut Vec<(usize, u16)>, out: &mut Vec<(usize, IfRef)>) {
    if seen.contains(&(d, vlan)) { return; }
    seen.push((d, vlan));
    let dev = sim.dev(d);
    if dev.l3_up(IfRef::Svi(vlan)) { out.push((d, IfRef::Svi(vlan))); }
    for (i, port) in dev.ports.iter().enumerate() {
        if Some(i) == ingress || !port.switchport || !port.link_up { continue; }
        if !sim.port_vlans(d, i).contains(&vlan) || sim.stp_state(d, i, vlan) != StpState::Forwarding { continue; }
        let tag = if port.oper_trunk && vlan != port.native { Some(vlan) } else { None };
        let (pd, pp) = port.peer.unwrap();
        arrive(sim, pd, pp, tag, seen, out);
    }
}

pub fn router_id(dev: &Device, o: &Ospf) -> u32 {
    if let Some(r) = o.router_id { return r; }
    let lo = dev.loopbacks.iter().filter(|l| !l.l3.shutdown).filter_map(|l| l.l3.ip.map(|x| x.0)).max();
    if let Some(r) = lo { return r; }
    let admin_up = |r: IfRef| match r { IfRef::Port(i) => !dev.ports[i].shutdown, IfRef::Sub(i) => !dev.subifs[i].l3.shutdown && !dev.ports[dev.subifs[i].parent].shutdown, IfRef::Svi(v) => dev.svis.iter().any(|s| s.vlan == v && !s.l3.shutdown), IfRef::Loop(_) => true };
    dev.all_ips().into_iter().filter(|(r, _, _)| if dev.kind == Kind::Router { admin_up(*r) } else { dev.l3_up(*r) }).map(|x| x.1).max().unwrap_or(0)
}
// Which OSPF area (if any) covers this interface address?
pub fn ospf_area(o: &Ospf, ip: u32) -> Option<u32> {
    o.networks.iter().find(|n| ip & !n.wildcard == n.net & !n.wildcard).map(|n| n.area)
}
fn is_passive(dev: &Device, o: &Ospf, r: IfRef) -> bool {
    let name = dev.if_name(r).to_ascii_lowercase();
    let listed = o.passive.iter().any(|p| p.to_ascii_lowercase() == name);
    if o.passive_default { !listed } else { listed }
}
// numeric interface setting stored as "<prefix> <n>" in L3::extra
pub fn l3_setting(dev: &Device, r: IfRef, prefix: &str) -> Option<u32> {
    let l = dev.l3(r)?;
    l.extra.iter().find_map(|x| x.strip_prefix(prefix).and_then(|v| v.trim().parse().ok()))
}
pub fn ospf_priority(dev: &Device, r: IfRef) -> u32 { l3_setting(dev, r, "ip ospf priority ").unwrap_or(1) }
pub fn ospf_p2p(dev: &Device, r: IfRef) -> bool { dev.l3(r).map_or(false, |l| l.extra.iter().any(|x| x == "ip ospf network point-to-point")) }
fn ospf_timers(dev: &Device, r: IfRef) -> (u32, u32) {
    let hello = l3_setting(dev, r, "ip ospf hello-interval ").unwrap_or(10);
    (hello, l3_setting(dev, r, "ip ospf dead-interval ").unwrap_or(hello * 4))
}
pub fn if_cost(dev: &Device, r: IfRef, o: &Ospf) -> u32 {
    if let Some(c) = l3_setting(dev, r, "ip ospf cost ") { return c; }
    if let Some(kbps) = l3_setting(dev, r, "bandwidth ") { if !matches!(r, IfRef::Loop(_)) { return ((o.auto_cost_ref.unwrap_or(100) as u64 * 1_000_000 / (kbps as u64 * 1000)).max(1)) as u32; } }
    let refbw = o.auto_cost_ref.unwrap_or(100) as u64 * 1_000_000;
    let gig = match r {
        IfRef::Port(p) => dev.ports[p].gig,
        IfRef::Sub(i) => dev.ports[dev.subifs[i].parent].gig,
        IfRef::Loop(_) => return 1,
        IfRef::Svi(_) => true,
    };
    let bw: u64 = if gig { 1_000_000_000 } else { 100_000_000 };
    ((refbw / bw).max(1)) as u32
}

pub fn compute_adjacencies(sim: &Sim) -> Vec<Adj> {
    let mut adj = vec![];
    for dev in sim.devs.iter().flatten() {
        if !dev.kind.is_ios() || !dev.routes_enabled() { continue; }
        for o in &dev.cfg.ospf {
            let rid = router_id(dev, o);
            for (r, ip, _m) in dev.all_ips() {
                if matches!(r, IfRef::Loop(_)) || !dev.l3_up(r) { continue; }
                let Some(area) = ospf_area(o, ip) else { continue };
                if is_passive(dev, o, r) { continue; }
                for (nd, nr) in l2_domain(sim, dev.id, r) {
                    let nbr = sim.dev(nd);
                    if !nbr.kind.is_ios() || !nbr.routes_enabled() { continue; }
                    let Some((nip, nm)) = nbr.l3(nr).and_then(|l| l.ip) else { continue };
                    if nip & nm != ip & nm { continue; }
                    if ospf_timers(dev, r) != ospf_timers(nbr, nr) { continue; }
                    for no in &nbr.cfg.ospf {
                        if ospf_area(no, nip) != Some(area) || is_passive(nbr, no, nr) { continue; }
                        let nrid = router_id(nbr, no);
                        if nrid == rid { continue; }
                        adj.push(Adj { dev: dev.id, iface: r, nbr: nd, nbr_iface: nr, nbr_ip: nip, nbr_rid: nrid, area });
                    }
                }
            }
        }
    }
    adj
}

pub fn ospf_recompute_all(sim: &mut Sim) {
    let any = sim.devs.iter().flatten().any(|d| !d.cfg.ospf.is_empty());
    if !any { if !sim.ospf_adj.is_empty() { sim.ospf_adj.clear(); sim.ospf_rt.clear(); } return; }
    let new = compute_adjacencies(sim);
    // log adjacency changes
    let old = std::mem::take(&mut sim.ospf_adj);
    for a in &new {
        if !old.iter().any(|o| o.dev == a.dev && o.nbr == a.nbr && o.iface == a.iface) {
            let pid = sim.dev(a.dev).cfg.ospf.first().map(|o| o.pid).unwrap_or(1);
            let ifn = sim.dev(a.dev).if_name(a.iface);
            sim.log(a.dev, &format!("%OSPF-5-ADJCHG: Process {}, Nbr {} on {} from LOADING to FULL, Loading Done", pid, ip_str(a.nbr_rid), ifn));
        }
    }
    for o in &old {
        if !new.iter().any(|a| o.dev == a.dev && o.nbr == a.nbr && o.iface == a.iface) && sim.exists(o.dev) {
            let pid = sim.dev(o.dev).cfg.ospf.first().map(|x| x.pid).unwrap_or(1);
            let ifn = sim.dev(o.dev).if_name(o.iface);
            sim.log(o.dev, &format!("%OSPF-5-ADJCHG: Process {}, Nbr {} on {} from FULL to DOWN, Neighbor Down: Interface down or detached", pid, ip_str(o.nbr_rid), ifn));
        }
    }
    sim.ospf_adj = new;
    // routes per device (Dijkstra over adjacency graph)
    let n = sim.devs.len();
    let mut rt: Vec<Vec<Route>> = vec![vec![]; n];
    for src in 0..n {
        if !sim.exists(src) || sim.dev(src).cfg.ospf.is_empty() || !sim.dev(src).routes_enabled() { continue; }
        rt[src] = dijkstra(sim, src);
    }
    sim.ospf_rt = rt;
}

fn advertised(dev: &Device) -> Vec<(u32, u32, u32)> {
    // (net, mask, cost) of OSPF-enabled interfaces
    let mut v = vec![];
    for o in &dev.cfg.ospf {
        for (r, ip, m) in dev.all_ips() {
            if !dev.l3_up(r) || ospf_area(o, ip).is_none() { continue; }
            let (net, mask) = if matches!(r, IfRef::Loop(_)) { (ip, u32::MAX) } else { (ip & m, m) };
            v.push((net, mask, if_cost(dev, r, o)));
        }
    }
    v
}

fn dijkstra(sim: &Sim, src: usize) -> Vec<Route> {
    let n = sim.devs.len();
    let mut dist = vec![u32::MAX; n];
    let mut first: Vec<Option<(IfRef, u32)>> = vec![None; n]; // first hop (out iface, next-hop ip)
    let mut done = vec![false; n];
    dist[src] = 0;
    loop {
        let u = (0..n).filter(|&i| !done[i] && dist[i] != u32::MAX).min_by_key(|&i| dist[i]);
        let Some(u) = u else { break };
        done[u] = true;
        let udev = sim.dev(u);
        let Some(uo) = udev.cfg.ospf.first() else { continue };
        for a in sim.ospf_adj.iter().filter(|a| a.dev == u) {
            // two-way: neighbor must also see us
            if !sim.ospf_adj.iter().any(|b| b.dev == a.nbr && b.nbr == u) { continue; }
            let c = dist[u].saturating_add(if_cost(udev, a.iface, uo));
            if c < dist[a.nbr] {
                dist[a.nbr] = c;
                first[a.nbr] = if u == src { Some((a.iface, a.nbr_ip)) } else { first[u] };
            }
        }
    }
    let me = sim.dev(src);
    let mine = advertised(me);
    let mut routes: Vec<Route> = vec![];
    for v in 0..n {
        if v == src || dist[v] == u32::MAX || !sim.exists(v) { continue; }
        let Some((oif, nh)) = first[v] else { continue };
        let vdev = sim.dev(v);
        for (net, mask, cost) in advertised(vdev) {
            if mine.iter().any(|m| m.0 == net && m.1 == mask) { continue; }
            let metric = dist[v] + cost;
            if let Some(r) = routes.iter_mut().find(|r| r.net == net && r.mask == mask) {
                if metric < r.metric { r.metric = metric; r.nh = Some(nh); r.iface = Some(oif); }
                continue;
            }
            routes.push(Route { net, mask, code: "O", ad: 110, metric, nh: Some(nh), iface: Some(oif) });
        }
        // default-information originate
        if vdev.cfg.ospf.iter().any(|o| o.default_originate) && vdev.cfg.routes.iter().any(|s| s.net == 0 && s.mask == 0) {
            if !routes.iter().any(|r| r.net == 0 && r.mask == 0) && !me.cfg.routes.iter().any(|s| s.net == 0 && s.mask == 0) {
                routes.push(Route { net: 0, mask: 0, code: "O*E2", ad: 110, metric: 1, nh: Some(nh), iface: Some(oif) });
            }
        }
    }
    routes
}

pub fn ospf_routes(sim: &Sim, d: usize) -> Vec<Route> {
    sim.ospf_rt.get(d).cloned().unwrap_or_default()
}
