// Simulator core: event queue, cabling/link state, layer 2 switching, DTP and spanning tree.
use crate::device::*;
use crate::net::*;
use crate::util::*;
use crate::cli::Console;
use crate::jobs::Job;
use std::collections::BinaryHeap;
use std::cmp::Ordering;

pub const LINK_DELAY: u64 = 150; // µs per hop
pub const SEC: u64 = 1_000_000;

#[derive(Clone)]
pub enum EvKind {
    Deliver { dev: usize, port: usize, frame: Frame, from: (usize, usize) },
    DevTimer { dev: usize },
    JobTimer { job: u64 },
    LineProto { dev: usize, port: usize },
}
#[derive(Clone)]
pub struct Ev { pub t: u64, pub seq: u64, pub kind: EvKind }
impl PartialEq for Ev { fn eq(&self, o: &Self) -> bool { self.t == o.t && self.seq == o.seq } }
impl Eq for Ev {}
impl PartialOrd for Ev { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for Ev { fn cmp(&self, o: &Self) -> Ordering { (o.t, o.seq).cmp(&(self.t, self.seq)) } }

#[derive(Clone)]
pub struct CapEvent { pub t: u64, pub from: usize, pub from_port: String, pub to: usize, pub to_port: String, pub proto: String, pub summary: String, pub layers: Vec<String>, pub dropped: bool, pub reason: String }

#[derive(Clone)]
pub struct Sim {
    pub devs: Vec<Option<Device>>,
    pub consoles: Vec<Console>,
    pub now: u64,
    pub q: BinaryHeap<Ev>,
    pub seq: u64,
    pub rng: Rng,
    pub capture: bool,
    pub cap: Vec<CapEvent>,
    pub jobs: Vec<Job>,
    pub next_job: u64,
    pub quiet: bool, // suppress console logs (used while loading configs)
    pub ospf_adj: Vec<crate::ospf::Adj>,
    pub ospf_rt: Vec<Vec<crate::l3::Route>>,
    pub admin_hint: Option<(usize, usize)>,
}

const OUIS: [[u8; 2]; 12] = [[0x00, 0x01], [0x00, 0x02], [0x00, 0x03], [0x00, 0x04], [0x00, 0x05], [0x00, 0x06], [0x00, 0x09], [0x00, 0x0A], [0x00, 0x0C], [0x00, 0x60], [0x00, 0x90], [0x00, 0xD0]];

impl Sim {
    pub fn new() -> Sim {
        Sim { devs: vec![], consoles: vec![], now: 0, q: BinaryHeap::new(), seq: 0, rng: Rng(0x9E3779B97F4A7C15), capture: false, cap: vec![], jobs: vec![], next_job: 1, quiet: false, ospf_adj: vec![], ospf_rt: vec![], admin_hint: None }
    }
    pub fn schedule(&mut self, delay: u64, kind: EvKind) {
        self.seq += 1;
        self.q.push(Ev { t: self.now + delay, seq: self.seq, kind });
    }
    pub fn dev(&self, id: usize) -> &Device { self.devs[id].as_ref().unwrap() }
    pub fn devm(&mut self, id: usize) -> &mut Device { self.devs[id].as_mut().unwrap() }
    pub fn exists(&self, id: usize) -> bool { id < self.devs.len() && self.devs[id].is_some() }

    pub fn log(&mut self, dev: usize, msg: &str) {
        if self.quiet { return; }
        if self.dev(dev).kind.is_host() { return; }
        let c = &mut self.consoles[dev];
        c.log(msg);
    }

    pub fn add_device(&mut self, kind: Kind, name: &str) -> Result<usize, String> {
        let name = if name.is_empty() {
            let pre = kind.default_prefix();
            let mut i = 0;
            loop {
                let cand = format!("{}{}", pre, i);
                if !self.devs.iter().flatten().any(|d| d.name() == cand) { break cand; }
                i += 1;
            }
        } else { name.to_string() };
        if self.devs.iter().flatten().any(|d| d.name() == name) { return Err(format!("A device named {} already exists.", name)); }
        let id = self.devs.len();
        let oui = OUIS[(self.rng.next() % OUIS.len() as u64) as usize];
        let r = self.rng.next();
        let mac = [oui[0], oui[1], (r >> 8) as u8, (r >> 16) as u8, (r >> 24) as u8 & 0xF0, 0];
        let mut d = Device::new(id, kind, &name, mac);
        d.booted_at = self.now;
        self.devs.push(Some(d));
        self.consoles.push(Console::new(id, kind));
        let jitter = self.rng.next() % SEC;
        self.schedule(jitter, EvKind::DevTimer { dev: id });
        if kind.is_switch() { self.svi_sync(id); }
        Ok(id)
    }
    pub fn remove_device(&mut self, id: usize) -> bool {
        if !self.exists(id) { return false; }
        for p in 0..self.dev(id).ports.len() { self.disconnect(id, p); }
        self.devs[id] = None;
        self.jobs.retain(|j| j.owner != id && j.origin != id);
        true
    }

    pub fn connect(&mut self, a: usize, pa: usize, b: usize, pb: usize) -> Result<(), String> {
        if a == b && pa == pb { return Err("Cannot connect a port to itself.".into()); }
        if self.dev(a).ports[pa].peer.is_some() { return Err(format!("{} {} is already connected.", self.dev(a).name(), self.dev(a).ports[pa].name)); }
        if self.dev(b).ports[pb].peer.is_some() { return Err(format!("{} {} is already connected.", self.dev(b).name(), self.dev(b).ports[pb].name)); }
        self.devm(a).ports[pa].peer = Some((b, pb));
        self.devm(b).ports[pb].peer = Some((a, pa));
        self.links_changed(&[a, b]);
        Ok(())
    }
    pub fn disconnect(&mut self, a: usize, pa: usize) -> bool {
        let Some((b, pb)) = self.dev(a).ports[pa].peer else { return false };
        self.devm(a).ports[pa].peer = None;
        if self.exists(b) { self.devm(b).ports[pb].peer = None; }
        let mut ds = vec![a];
        if self.exists(b) { ds.push(b); }
        self.links_changed(&ds);
        true
    }

    // Re-evaluate physical link state for every port on these devices (and their peers),
    // then DTP, STP membership and SVI state.
    pub fn links_changed(&mut self, devs: &[usize]) {
        let mut touched: Vec<usize> = devs.to_vec();
        for &d in devs {
            for p in &self.dev(d).ports { if let Some((pd, _)) = p.peer { if !touched.contains(&pd) { touched.push(pd); } } }
        }
        let mut changed: Vec<(usize, usize, bool)> = vec![];
        for &d in &touched {
            if !self.exists(d) { continue; }
            for pi in 0..self.dev(d).ports.len() {
                let p = &self.dev(d).ports[pi];
                let up = p.admin_up() && match p.peer {
                    Some((pd, pp)) => self.exists(pd) && self.dev(pd).ports[pp].admin_up(),
                    None => false,
                };
                if up != p.link_up { changed.push((d, pi, up)); }
            }
        }
        for &(d, pi, up) in &changed {
            let now = self.now;
            let (name, admin) = {
                let p = &mut self.devm(d).ports[pi];
                p.link_up = up;
                p.line_up = up;
                p.link_since = now;
                if !up { p.got_rapid_bpdu = false; p.edge_lost = false; }
                (p.name.clone(), p.shutdown)
            };
            if up {
                if self.admin_hint == Some((d, pi)) { self.log(d, &format!("%LINK-5-CHANGED: Interface {}, changed state to up", name)); }
                else { self.log(d, &format!("%LINK-3-UPDOWN: Interface {}, changed state to up", name)); }
                self.log(d, &format!("%LINEPROTO-5-UPDOWN: Line protocol on Interface {}, changed state to up", name));
            } else {
                if admin { self.log(d, &format!("%LINK-5-CHANGED: Interface {}, changed state to administratively down", name)); }
                else { self.log(d, &format!("%LINK-3-UPDOWN: Interface {}, changed state to down", name)); }
                self.log(d, &format!("%LINEPROTO-5-UPDOWN: Line protocol on Interface {}, changed state to down", name));
                let dm = self.devm(d);
                dm.mac_table.retain(|e| e.port != pi || e.stat || e.sticky);
                if !dm.kind.is_switch() || !dm.ports[pi].switchport {
                    let refs: Vec<IfRef> = std::iter::once(IfRef::Port(pi)).chain(dm.subifs.iter().enumerate().filter(|(_, s)| s.parent == pi).map(|(i, _)| IfRef::Sub(i))).collect();
                    dm.arp.retain(|a| !refs.contains(&a.iface));
                }
            }
        }
        for &d in &touched {
            if !self.exists(d) { continue; }
            if self.dev(d).kind.is_switch() { self.dtp_sync(d); }
        }
        for &d in &touched {
            if !self.exists(d) { continue; }
            if self.dev(d).kind.is_switch() { self.stp_sync(d); self.svi_sync(d); }
        }
        // Hosts with DHCP retry when their link comes up.
        for &(d, pi, up) in &changed {
            if up && self.dev(d).kind.is_host() && pi == 0 && self.dev(d).host.dhcp && self.dev(d).host.ip == 0 {
                crate::l3::dhcp_client_start(self, d);
            }
        }
        for &(d, _, _) in &changed { if self.exists(d) && self.dev(d).kind.is_ios() { crate::ospf::ospf_recompute_all(self); break; } }
    }

    // Administrative change on a port (shutdown / no shutdown / err-disable / recovery).
    pub fn port_admin_changed(&mut self, d: usize, _pi: usize) { self.links_changed(&[d]); }

    pub fn err_disable(&mut self, d: usize, pi: usize, reason: &str) {
        let name = self.dev(d).ports[pi].name.clone();
        let short = self.dev(d).ports[pi].short.replace("Gig", "Gi");
        match reason {
            "bpduguard" => self.log(d, &format!("%SPANTREE-2-BLOCK_BPDUGUARD: Received BPDU on port {} with BPDU Guard enabled. Disabling port.", name)),
            "psecure-violation" => {}
            _ => {}
        }
        self.log(d, &format!("%PM-4-ERR_DISABLE: {} error detected on {}, putting {} in err-disable state", reason, short, short));
        self.devm(d).ports[pi].err_disabled = Some(reason.to_string());
        let now = self.now;
        self.devm(d).ports[pi].err_since = now;
        self.port_admin_changed(d, pi);
    }

    // ---- frame transmission ----
    pub fn tx(&mut self, d: usize, pi: usize, frame: Frame) {
        let p = &self.dev(d).ports[pi];
        if !p.link_up { return; }
        let Some((pd, pp)) = p.peer else { return };
        if self.capture {
            let c = CapEvent { t: self.now, from: d, from_port: short_name2(&p.name), to: pd, to_port: short_name2(&self.dev(pd).ports[pp].name), proto: frame.proto().into(), summary: frame.summary(), layers: frame.layers(), dropped: false, reason: String::new() };
            if self.cap.len() >= 20_000 { self.cap.drain(..10_000); } self.cap.push(c);
        }
        self.devm(d).ports[pi].tx_pkts += 1;
        self.schedule(LINK_DELAY, EvKind::Deliver { dev: pd, port: pp, frame, from: (d, pi) });
    }

    pub fn run_until(&mut self, t: u64) -> u32 {
        let mut n = 0;
        while let Some(ev) = self.q.peek() {
            if ev.t > t { break; }
            let ev = self.q.pop().unwrap();
            self.now = ev.t;
            self.handle(ev.kind);
            n += 1;
            if n > 200_000 { break; } // storm guard per tick
        }
        if self.now < t { self.now = t; }
        n
    }
    pub fn step(&mut self) -> bool {
        // skip housekeeping timers so "step" lands on the next frame
        while let Some(ev) = self.q.pop() {
            self.now = self.now.max(ev.t);
            let is_frame = matches!(ev.kind, EvKind::Deliver { .. });
            self.handle(ev.kind);
            if is_frame { return true; }
        }
        false
    }

    fn handle(&mut self, k: EvKind) {
        match k {
            EvKind::Deliver { dev, port, frame, .. } => {
                if !self.exists(dev) { return; }
                if !self.dev(dev).ports[port].link_up { return; }
                self.devm(dev).ports[port].rx_pkts += 1;
                self.receive(dev, port, frame);
            }
            EvKind::DevTimer { dev } => {
                if !self.exists(dev) { return; }
                self.housekeeping(dev);
                self.schedule(SEC, EvKind::DevTimer { dev });
            }
            EvKind::JobTimer { job } => crate::jobs::job_timer(self, job),
            EvKind::LineProto { .. } => {}
        }
    }

    fn receive(&mut self, d: usize, pi: usize, f: Frame) {
        let kind = self.dev(d).kind;
        if kind.is_switch() && self.dev(d).ports[pi].switchport {
            self.l2_receive(d, pi, f);
        } else if kind.is_host() {
            let mac = self.dev(d).ports[0].mac;
            if f.dst != mac && f.dst != BCAST { return; }
            if f.vlan.is_some() { return; }
            crate::l3::l3_receive(self, d, IfRef::Port(0), f);
        } else {
            // routed port (router or L3 switch "no switchport")
            if let Payload::Cdp { .. } | Payload::Dtp | Payload::Bpdu(_) = f.payload { return; }
            let iface = match f.vlan {
                Some(v) => match self.dev(d).subifs.iter().position(|s| s.parent == pi && s.encap == Some(v) && !s.native) { Some(i) => IfRef::Sub(i), None => return },
                None => match self.dev(d).subifs.iter().position(|s| s.parent == pi && s.native) { Some(i) => IfRef::Sub(i), None => IfRef::Port(pi) },
            };
            let mac = self.dev(d).if_mac(iface);
            if f.dst != mac && f.dst != BCAST { return; }
            if !self.dev(d).l3_up(iface) { return; }
            crate::l3::l3_receive(self, d, iface, f);
        }
    }

    // ---------------- Layer 2 ----------------
    pub fn port_vlans(&self, d: usize, pi: usize) -> Vec<u16> {
        let dev = self.dev(d);
        let p = &dev.ports[pi];
        if !p.switchport { return vec![]; }
        if p.oper_trunk {
            dev.cfg.vlans.keys().copied().filter(|v| p.allowed.contains(*v) && !(1002..=1005).contains(v) && !dev.cfg.vlan_shut.contains(v)).collect()
        } else {
            let mut v = vec![p.access_vlan];
            if let Some(vv) = p.voice_vlan { v.push(vv); }
            v
        }
    }
    pub fn stp_state(&self, d: usize, pi: usize, vlan: u16) -> StpState {
        match self.dev(d).stp.get(&vlan).and_then(|i| i.ports.get(&pi)) {
            Some(sp) => sp.state,
            None => StpState::Blocking,
        }
    }
    fn l2_receive(&mut self, d: usize, pi: usize, f: Frame) {
        let (oper_trunk, access, native) = { let p = &self.dev(d).ports[pi]; (p.oper_trunk, p.access_vlan, p.native) };
        // control plane
        match &f.payload {
            Payload::Bpdu(b) => { let b = b.clone(); self.stp_rx(d, pi, b, f.vlan); return; }
            Payload::Dtp | Payload::Cdp { .. } => { return; }
            _ => {}
        }
        let vlan = if oper_trunk {
            match f.vlan { Some(v) => v, None => native }
        } else {
            match f.vlan { Some(v) if Some(v) == self.dev(d).ports[pi].voice_vlan => v, Some(_) => return, None => access }
        };
        if !self.port_vlans(d, pi).contains(&vlan) { return; }
        if !self.dev(d).vlan_exists(vlan) { return; }
        let st = self.stp_state(d, pi, vlan);
        if st != StpState::Forwarding && st != StpState::Learning { return; }
        // port security
        if self.dev(d).ports[pi].psec.enabled && !oper_trunk {
            if !self.psec_check(d, pi, f.src, vlan) { return; }
        }
        self.mac_learn(d, pi, vlan, f.src);
        if st != StpState::Forwarding { return; }
        // deliver to our own SVI?
        let base = self.dev(d).base_mac;
        if f.dst == base || f.dst == BCAST {
            if self.dev(d).svis.iter().any(|s| s.vlan == vlan) && self.dev(d).l3_up(IfRef::Svi(vlan)) {
                let mut g = f.clone();
                g.vlan = None;
                crate::l3::l3_receive(self, d, IfRef::Svi(vlan), g);
            }
            if f.dst == base { return; }
        }
        self.l2_forward(d, Some(pi), vlan, f);
    }
    fn mac_learn(&mut self, d: usize, pi: usize, vlan: u16, src: Mac) {
        if src == BCAST || src[0] & 1 == 1 { return; }
        let now = self.now;
        let dev = self.devm(d);
        if let Some(e) = dev.mac_table.iter_mut().find(|e| e.vlan == vlan && e.mac == src) {
            if e.stat || e.sticky { return; }
            e.port = pi;
            e.t = now;
        } else {
            dev.mac_table.push(MacEntry { vlan, mac: src, port: pi, stat: false, sticky: false, t: now });
        }
    }
    // Forward within a VLAN. `ingress` None = frame originated by this switch.
    pub fn l2_forward(&mut self, d: usize, ingress: Option<usize>, vlan: u16, mut f: Frame) {
        f.vlan = None;
        let known = if f.dst != BCAST && f.dst[0] & 1 == 0 {
            self.dev(d).mac_table.iter().find(|e| e.vlan == vlan && e.mac == f.dst).map(|e| e.port)
        } else { None };
        let out: Vec<usize> = match known {
            Some(p) => if Some(p) == ingress { vec![] } else { vec![p] },
            None => (0..self.dev(d).ports.len()).filter(|&p| Some(p) != ingress).collect(),
        };
        for p in out {
            let port = &self.dev(d).ports[p];
            if !port.switchport || !port.link_up { continue; }
            if !self.port_vlans(d, p).contains(&vlan) { continue; }
            if self.stp_state(d, p, vlan) != StpState::Forwarding { continue; }
            let mut g = f.clone();
            if port.oper_trunk && vlan != port.native { g.vlan = Some(vlan); }
            if !port.oper_trunk && Some(vlan) == port.voice_vlan && vlan != port.access_vlan { g.vlan = Some(vlan); }
            self.tx(d, p, g);
        }
    }

    fn psec_check(&mut self, d: usize, pi: usize, src: Mac, vlan: u16) -> bool {
        let p = &self.dev(d).ports[pi];
        let ps = &p.psec;
        let known = ps.static_macs.iter().chain(ps.sticky_macs.iter()).chain(ps.learned.iter()).any(|(m, _)| *m == src);
        if known { self.devm(d).ports[pi].psec.last_src = Some((src, vlan)); return true; }
        let count = ps.static_macs.len() + ps.sticky_macs.len() + ps.learned.len();
        if (count as u32) < ps.max {
            let sticky = ps.sticky;
            let now = self.now;
            let dm = self.devm(d);
            if sticky {
                dm.ports[pi].psec.sticky_macs.push((src, vlan));
                dm.mac_table.retain(|e| !(e.vlan == vlan && e.mac == src));
                dm.mac_table.push(MacEntry { vlan, mac: src, port: pi, stat: false, sticky: true, t: now });
            } else {
                dm.ports[pi].psec.learned.push((src, vlan));
            }
            dm.ports[pi].psec.last_src = Some((src, vlan));
            return true;
        }
        // violation
        let viol = ps.violation;
        {
            let pm = &mut self.devm(d).ports[pi];
            pm.psec.violations += 1;
            pm.psec.last_src = Some((src, vlan));
        }
        match viol {
            Viol::Protect => false,
            Viol::Restrict => {
                let short = self.dev(d).ports[pi].name.clone();
                self.log(d, &format!("%PORT_SECURITY-2-PSECURE_VIOLATION: Security violation occurred, caused by MAC address {} on port {}.", mac_dotted(&src), short));
                false
            }
            Viol::Shutdown => {
                let name = self.dev(d).ports[pi].name.clone();
                self.log(d, &format!("%PORT_SECURITY-2-PSECURE_VIOLATION: Security violation occurred, caused by MAC address {} on port {}.", mac_dotted(&src), name));
                self.err_disable(d, pi, "psecure-violation");
                false
            }
        }
    }

    // ---------------- DTP ----------------
    pub fn dtp_sync(&mut self, d: usize) {
        let n = self.dev(d).ports.len();
        let mut changed = vec![];
        for pi in 0..n {
            let p = &self.dev(d).ports[pi];
            if !p.switchport { continue; }
            let want = if !p.link_up { p.mode == SwMode::Trunk } else {
                let (pd, pp) = p.peer.unwrap();
                let peer = &self.dev(pd).ports[pp];
                let peer_kind = self.dev(pd).kind;
                // peer mode as seen through DTP: None = peer sends no DTP
                let peer_mode = if peer_kind.is_switch() && peer.switchport && !peer.nonegotiate { Some(peer.mode) } else { None };
                match p.mode {
                    SwMode::Access => false,
                    SwMode::Trunk => true,
                    SwMode::DynDesirable => matches!(peer_mode, Some(SwMode::Trunk) | Some(SwMode::DynDesirable) | Some(SwMode::DynAuto)),
                    SwMode::DynAuto => matches!(peer_mode, Some(SwMode::Trunk) | Some(SwMode::DynDesirable)),
                }
            };
            if want != p.oper_trunk { changed.push((pi, want)); }
        }
        for (pi, want) in changed {
            self.devm(d).ports[pi].oper_trunk = want;
            self.devm(d).mac_table.retain(|e| e.port != pi || e.stat || e.sticky);
        }
    }

    // ---------------- SVIs ----------------
    pub fn svi_sync(&mut self, d: usize) {
        let vl: Vec<u16> = self.dev(d).svis.iter().map(|s| s.vlan).collect();
        for v in vl {
            let any = self.dev(d).vlan_exists(v) && !self.dev(d).cfg.vlan_shut.contains(&v) && (0..self.dev(d).ports.len()).any(|p| {
                let port = &self.dev(d).ports[p];
                port.switchport && port.link_up && self.port_vlans(d, p).contains(&v) && self.stp_state(d, p, v) == StpState::Forwarding
            });
            let (shut, was) = { let s = self.dev(d).svis.iter().find(|s| s.vlan == v).unwrap(); (s.l3.shutdown, s.line_up) };
            let up = any && !shut;
            if up != was {
                if let Some(s) = self.devm(d).svis.iter_mut().find(|s| s.vlan == v) { s.line_up = up; }
                self.log(d, &format!("%LINEPROTO-5-UPDOWN: Line protocol on Interface Vlan{}, changed state to {}", v, if up { "up" } else { "down" }));
            }
        }
    }

    // ---------------- STP ----------------
    pub fn stp_port_cost(&self, d: usize, pi: usize) -> u32 {
        let p = &self.dev(d).ports[pi];
        p.stp_cost.unwrap_or(if p.gig { 4 } else { 19 })
    }
    pub fn stp_port_id(&self, d: usize, pi: usize) -> u16 { ((self.dev(d).ports[pi].stp_prio as u16) << 8) | (pi as u16 + 1) }
    fn bridge_id(&self, d: usize, vlan: u16) -> (u16, Mac) { (self.dev(d).stp_bridge_prio(vlan), self.dev(d).base_mac) }
    fn is_edge(&self, d: usize, pi: usize) -> bool {
        let dev = self.dev(d);
        let p = &dev.ports[pi];
        let pf = p.portfast.unwrap_or(dev.cfg.portfast_default && !p.oper_trunk);
        pf && !p.edge_lost && (!p.oper_trunk || p.portfast == Some(true))
    }

    // Make STP instances/ports match current VLAN membership of up ports.
    pub fn stp_sync(&mut self, d: usize) {
        let now = self.now;
        let rapid = self.dev(d).cfg.stp_mode == StpMode::Rapid;
        let vlans: Vec<u16> = self.dev(d).cfg.vlans.keys().copied().filter(|v| !(1002..=1005).contains(v)).collect();
        let mut members: Vec<(u16, Vec<usize>)> = vec![];
        for &v in &vlans {
            let ports: Vec<usize> = (0..self.dev(d).ports.len()).filter(|&p| { let port = &self.dev(d).ports[p]; port.switchport && port.link_up && self.port_vlans(d, p).contains(&v) }).collect();
            members.push((v, ports));
        }
        let mut recompute = vec![];
        for (v, ports) in members {
            let bid = self.bridge_id(d, v);
            let edges: Vec<bool> = ports.iter().map(|&p| self.is_edge(d, p)).collect();
            let dev = self.devm(d);
            if ports.is_empty() { dev.stp.remove(&v); continue; }
            let inst = dev.stp.entry(v).or_insert(StpInst { vlan: v, root: bid, root_cost: 0, root_port: None, ports: Default::default(), tc_until: 0 });
            let before = inst.ports.len();
            inst.ports.retain(|p, _| ports.contains(p));
            let mut added = false;
            for (i, &p) in ports.iter().enumerate() {
                if !inst.ports.contains_key(&p) {
                    let (state, role) = if edges[i] { (StpState::Forwarding, StpRole::Desg) } else if rapid { (StpState::Learning, StpRole::Desg) } else { (StpState::Listening, StpRole::Desg) };
                    let st = if edges[i] { state } else if rapid { StpState::Blocking } else { state };
                    inst.ports.insert(p, StpPort { role, state: st, since: now, rx: None });
                    added = true;
                }
            }
            if added || inst.ports.len() != before { recompute.push(v); }
        }
        let existing: Vec<u16> = self.dev(d).stp.keys().copied().collect();
        for v in existing { if !vlans.contains(&v) { self.devm(d).stp.remove(&v); } }
        for v in recompute { self.stp_recompute(d, v); self.stp_send(d, v); }
    }

    fn stp_rx(&mut self, d: usize, pi: usize, b: Bpdu, tag: Option<u16>) {
        // BPDU guard / portfast
        let (pf_guard, edge) = {
            let dev = self.dev(d);
            let p = &dev.ports[pi];
            let edge = self.is_edge(d, pi);
            let guard = p.bpduguard.unwrap_or(dev.cfg.bpduguard_default && edge);
            (guard && (edge || p.portfast == Some(true) || dev.cfg.portfast_default), edge)
        };
        if pf_guard { self.err_disable(d, pi, "bpduguard"); return; }
        if edge { self.devm(d).ports[pi].edge_lost = true; }
        if b.rapid { self.devm(d).ports[pi].got_rapid_bpdu = true; }
        let vlan = if self.dev(d).ports[pi].oper_trunk { tag.unwrap_or(self.dev(d).ports[pi].native) } else { self.dev(d).ports[pi].access_vlan };
        let vlan = if b.vlan != 0 && self.dev(d).ports[pi].oper_trunk { b.vlan } else { vlan };
        let now = self.now;
        let dev = self.devm(d);
        let Some(inst) = dev.stp.get_mut(&vlan) else { return };
        let Some(sp) = inst.ports.get_mut(&pi) else { return };
        if b.tc { inst.tc_until = now + 15 * SEC; }
        sp.rx = Some((b, now));
        self.stp_recompute(d, vlan);
    }

    // Recompute root, roles and (initial) states for one instance.
    pub fn stp_recompute(&mut self, d: usize, vlan: u16) {
        let now = self.now;
        let my = self.bridge_id(d, vlan);
        let rapid = self.dev(d).cfg.stp_mode == StpMode::Rapid;
        let Some(inst) = self.dev(d).stp.get(&vlan) else { return };
        let ports: Vec<usize> = inst.ports.keys().copied().collect();
        // best path to root
        let mut best: Option<((u16, Mac), u32, (u16, Mac), u16, u16, usize)> = None;
        for &p in &ports {
            if let Some((b, _)) = &inst.ports[&p].rx {
                let cand = (b.root.key(), b.cost + self.stp_port_cost(d, p), b.bridge.key(), b.port_id, self.stp_port_id(d, p), p);
                if best.as_ref().map_or(true, |x| (cand.0, cand.1, cand.2, cand.3, cand.4) < (x.0, x.1, x.2, x.3, x.4)) { best = Some(cand); }
            }
        }
        let (root, root_cost, root_port) = match &best {
            Some(b) if b.0 < my => (b.0, b.1, Some(b.5)),
            _ => (my, 0, None),
        };
        let mut roles: Vec<(usize, StpRole)> = vec![];
        for &p in &ports {
            if Some(p) == root_port { roles.push((p, StpRole::Root)); continue; }
            let mine = (root, root_cost, my, self.stp_port_id(d, p));
            let role = match &inst.ports[&p].rx {
                Some((b, _)) => {
                    let theirs = (b.root.key(), b.cost, b.bridge.key(), b.port_id);
                    if mine < theirs { StpRole::Desg } else if b.bridge.key() == my { StpRole::Back } else { StpRole::Altn }
                }
                None => StpRole::Desg,
            };
            roles.push((p, role));
        }
        let edges: Vec<(usize, bool)> = ports.iter().map(|&p| (p, self.is_edge(d, p))).collect();
        let rapid_peer: Vec<(usize, bool)> = ports.iter().map(|&p| (p, self.dev(d).ports[p].got_rapid_bpdu)).collect();
        let mut topo_change = false;
        let inst = self.devm(d).stp.get_mut(&vlan).unwrap();
        let root_changed = inst.root != root;
        inst.root = root; inst.root_cost = root_cost; inst.root_port = root_port;
        for (p, role) in roles {
            let edge = edges.iter().find(|x| x.0 == p).unwrap().1;
            let rpeer = rapid_peer.iter().find(|x| x.0 == p).unwrap().1;
            let sp = inst.ports.get_mut(&p).unwrap();
            let old = sp.role;
            sp.role = role;
            match role {
                StpRole::Altn | StpRole::Back => { if sp.state != StpState::Blocking { sp.state = StpState::Blocking; sp.since = now; } }
                StpRole::Root | StpRole::Desg | StpRole::Disabled => {
                    if edge { sp.state = StpState::Forwarding; }
                    else if sp.state == StpState::Blocking {
                        if rapid && (role == StpRole::Root || rpeer) {
                            if role == StpRole::Root { sp.state = StpState::Forwarding; topo_change = true; } else { sp.state = StpState::Learning; sp.since = now; }
                        } else { sp.state = StpState::Listening; sp.since = now; } // (rapid slow path: 15s discarding + 15s learning)
                    }
                }
            }
            if old != role && (old == StpRole::Root || role == StpRole::Root) { topo_change = true; }
        }
        if topo_change || root_changed {
            inst.tc_until = now + 15 * SEC;
            let dev = self.devm(d);
            dev.mac_table.retain(|e| e.vlan != vlan || e.stat || e.sticky);
        }
        self.svi_sync(d);
    }

    pub fn stp_send(&mut self, d: usize, vlan: u16) {
        let Some(inst) = self.dev(d).stp.get(&vlan) else { return };
        let my = self.bridge_id(d, vlan);
        let rapid = self.dev(d).cfg.stp_mode == StpMode::Rapid;
        let tc = inst.tc_until > self.now;
        let list: Vec<usize> = inst.ports.iter().filter(|(_, sp)| sp.role == StpRole::Desg || (rapid && sp.role != StpRole::Disabled)).map(|(p, _)| *p).collect();
        let (root, cost) = (inst.root, inst.root_cost);
        for p in list {
            if rapid && self.dev(d).stp[&vlan].ports[&p].role != StpRole::Desg { continue; }
            let port = &self.dev(d).ports[p];
            let tag = if port.oper_trunk && vlan != port.native { Some(vlan) } else { None };
            let b = Bpdu { vlan, rapid, root: BridgeId { prio: root.0, mac: root.1 }, cost, bridge: BridgeId { prio: my.0, mac: my.1 }, port_id: self.stp_port_id(d, p), tc };
            let src = port.mac;
            self.tx(d, p, Frame { src, dst: [0x01, 0x00, 0x0c, 0xcc, 0xcc, 0xcd], vlan: tag, payload: Payload::Bpdu(b) });
        }
    }

    fn housekeeping(&mut self, d: usize) {
        let now = self.now;
        let secs = (now - self.dev(d).booted_at) / SEC;
        if self.dev(d).kind.is_switch() && !self.dev(d).cfg.errdisable_causes.is_empty() {
            let iv = self.dev(d).cfg.errdisable_interval.unwrap_or(300) as u64 * SEC;
            let causes = self.dev(d).cfg.errdisable_causes.clone();
            for pi in 0..self.dev(d).ports.len() {
                let p = &self.dev(d).ports[pi];
                let Some(r) = p.err_disabled.clone() else { continue };
                if !(causes.contains(&r) || causes.iter().any(|c| c == "all")) || now.saturating_sub(p.err_since) < iv { continue; }
                let short = p.short.replace("Gig", "Gi");
                self.log(d, &format!("%PM-4-ERR_RECOVER: Attempting to recover from {} err-disable state on {}", r, short));
                let pm = &mut self.devm(d).ports[pi];
                pm.err_disabled = None;
                pm.psec.learned.clear();
                self.admin_hint = Some((d, pi));
                self.port_admin_changed(d, pi);
                self.admin_hint = None;
            }
        }
        if self.dev(d).kind.is_switch() {
            let rapid = self.dev(d).cfg.stp_mode == StpMode::Rapid;
            let max_age = if rapid { 6 * SEC } else { 20 * SEC };
            let vlans: Vec<u16> = self.dev(d).stp.keys().copied().collect();
            for v in vlans {
                let mut expired = false;
                let mut moved = false;
                {
                    let inst = self.devm(d).stp.get_mut(&v).unwrap();
                    for sp in inst.ports.values_mut() {
                        if let Some((_, t)) = &sp.rx { if now.saturating_sub(*t) > max_age { sp.rx = None; expired = true; } }
                        let age = now.saturating_sub(sp.since);
                        match sp.state {
                            StpState::Listening if age >= 15 * SEC => { sp.state = StpState::Learning; sp.since = now; moved = true; }
                            StpState::Learning if age >= 15 * SEC => { sp.state = StpState::Forwarding; sp.since = now; moved = true; }
                            _ => {}
                        }
                    }
                }
                // rapid fast path: designated ports facing an RSTP neighbor forward ~1s after proposal
                if rapid {
                    let fast: Vec<usize> = self.dev(d).stp[&v].ports.iter().filter(|(p, sp)| sp.state == StpState::Learning && sp.role == StpRole::Desg && self.dev(d).ports[**p].got_rapid_bpdu && now.saturating_sub(sp.since) >= SEC).map(|(p, _)| *p).collect();
                    for p in fast { let sp = self.devm(d).stp.get_mut(&v).unwrap().ports.get_mut(&p).unwrap(); sp.state = StpState::Forwarding; sp.since = now; moved = true; }
                }
                if expired { self.stp_recompute(d, v); }
                if moved { self.svi_sync(d); }
                if secs % 2 == 0 { self.stp_send(d, v); }
            }
            // MAC aging (300 s)
            let dm = self.devm(d);
            dm.mac_table.retain(|e| e.stat || e.sticky || now.saturating_sub(e.t) < 300 * SEC);
        }
        // ARP aging: hosts 2 min (PT-like), IOS 4 h
        let ttl = if self.dev(d).kind.is_host() { 120 * SEC } else { 4 * 3600 * SEC };
        self.devm(d).arp.retain(|a| now.saturating_sub(a.t) < ttl);
        self.devm(d).pending.retain(|x| now.saturating_sub(x.3) < 3 * SEC);
        if secs % 10 == 0 && self.dev(d).kind.is_ios() { crate::ospf::ospf_recompute_all(self); }
        if secs % 60 == 30 { self.cdp_native_check(d); }
    }

    fn cdp_native_check(&mut self, d: usize) {
        if !self.dev(d).kind.is_switch() || !self.dev(d).cfg.cdp_run { return; }
        let mut msgs = vec![];
        for p in &self.dev(d).ports {
            if !p.link_up || !p.oper_trunk || !p.cdp { continue; }
            let (pd, pp) = p.peer.unwrap();
            let peer = &self.dev(pd);
            if !peer.kind.is_switch() || !peer.cfg.cdp_run { continue; }
            let pport = &peer.ports[pp];
            if pport.oper_trunk && pport.native != p.native {
                msgs.push(format!("%CDP-4-NATIVE_VLAN_MISMATCH: Native VLAN mismatch discovered on {} ({}), with {} {} ({}).", p.name, p.native, peer.name(), pport.name, pport.native));
            }
        }
        for m in msgs { self.log(d, &m); }
    }
}
