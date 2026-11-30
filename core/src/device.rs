// Device data model: hardware (ports), configuration, and runtime state.
use crate::util::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Router, Switch, L3Switch, Pc, Laptop, Server }
impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s { "router" => Kind::Router, "switch" => Kind::Switch, "l3switch" => Kind::L3Switch, "pc" => Kind::Pc, "laptop" => Kind::Laptop, "server" => Kind::Server, _ => return None })
    }
    pub fn as_str(&self) -> &'static str {
        match self { Kind::Router => "router", Kind::Switch => "switch", Kind::L3Switch => "l3switch", Kind::Pc => "pc", Kind::Laptop => "laptop", Kind::Server => "server" }
    }
    pub fn model(&self) -> &'static str {
        match self { Kind::Router => "2911", Kind::Switch => "2960", Kind::L3Switch => "3560", Kind::Pc => "PC", Kind::Laptop => "Laptop", Kind::Server => "Server" }
    }
    pub fn default_prefix(&self) -> &'static str {
        match self { Kind::Router => "Router", Kind::Switch => "Switch", Kind::L3Switch => "Multilayer Switch", Kind::Pc => "PC", Kind::Laptop => "Laptop", Kind::Server => "Server" }
    }
    pub fn is_host(&self) -> bool { matches!(self, Kind::Pc | Kind::Laptop | Kind::Server) }
    pub fn is_switch(&self) -> bool { matches!(self, Kind::Switch | Kind::L3Switch) }
    pub fn is_ios(&self) -> bool { !self.is_host() }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SwMode { Access, Trunk, DynAuto, DynDesirable }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Encap { Auto, Dot1q, Isl }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Viol { Shutdown, Restrict, Protect }

#[derive(Clone)]
pub struct PortSec {
    pub enabled: bool,
    pub max: u32,
    pub violation: Viol,
    pub sticky: bool,
    pub static_macs: Vec<(Mac, u16)>,
    pub sticky_macs: Vec<(Mac, u16)>,
    pub learned: Vec<(Mac, u16)>,
    pub violations: u32,
    pub last_src: Option<(Mac, u16)>,
}
impl Default for PortSec {
    fn default() -> Self { PortSec { enabled: false, max: 1, violation: Viol::Shutdown, sticky: false, static_macs: vec![], sticky_macs: vec![], learned: vec![], violations: 0, last_src: None } }
}

#[derive(Clone, Default)]
pub struct L3 {
    pub ip: Option<(u32, u32)>,
    pub secondary: Vec<(u32, u32)>,
    pub dhcp: bool,
    pub shutdown: bool,
    pub desc: String,
    pub helpers: Vec<u32>,
    pub acl_in: Option<String>,
    pub acl_out: Option<String>,
    pub nat: u8, // 0 none, 1 inside, 2 outside
    pub extra: Vec<String>, // accepted settings with no simulated effect, shown in running-config
}

#[derive(Clone)]
pub struct Port {
    pub name: String,
    pub short: String,
    pub gig: bool,
    pub mac: Mac,
    pub peer: Option<(usize, usize)>,
    pub shutdown: bool,
    pub desc: String,
    pub speed: String,
    pub duplex: String,
    pub switchport: bool,
    pub mode: SwMode,
    pub mode_set: bool, // "switchport mode" explicitly configured
    pub access_vlan: u16,
    pub native: u16,
    pub allowed: VlanSet,
    pub nonegotiate: bool,
    pub voice_vlan: Option<u16>,
    pub encap: Encap,
    pub portfast: Option<bool>,
    pub bpduguard: Option<bool>,
    pub stp_prio: u8,
    pub stp_cost: Option<u32>,
    pub psec: PortSec,
    pub l3: L3,
    pub cdp: bool,
    // runtime
    pub err_disabled: Option<String>,
    pub err_since: u64,
    pub line_up: bool,
    pub link_up: bool,
    pub oper_trunk: bool,
    pub link_since: u64,
    pub got_rapid_bpdu: bool,
    pub edge_lost: bool,
    pub rx_pkts: u64,
    pub tx_pkts: u64,
}
impl Port {
    pub fn new(name: &str, short: &str, gig: bool, mac: Mac, switchport: bool) -> Port {
        Port {
            name: name.into(), short: short.into(), gig, mac, peer: None,
            shutdown: !switchport, desc: String::new(), speed: "auto".into(), duplex: "auto".into(),
            switchport, mode: SwMode::DynAuto, mode_set: false, access_vlan: 1, native: 1, allowed: VlanSet::all(),
            nonegotiate: false, voice_vlan: None, encap: Encap::Auto, portfast: None, bpduguard: None, stp_prio: 128, stp_cost: None,
            psec: PortSec::default(), l3: L3::default(), cdp: true,
            err_disabled: None, err_since: 0, line_up: false, link_up: false, oper_trunk: false, link_since: 0, got_rapid_bpdu: false, edge_lost: false,
            rx_pkts: 0, tx_pkts: 0,
        }
    }
    pub fn admin_up(&self) -> bool { !self.shutdown && self.err_disabled.is_none() }
}

#[derive(Clone)]
pub struct SubIf { pub parent: usize, pub num: u32, pub encap: Option<u16>, pub native: bool, pub l3: L3 }
#[derive(Clone)]
pub struct Svi { pub vlan: u16, pub l3: L3, pub line_up: bool }
#[derive(Clone)]
pub struct Loopback { pub num: u32, pub l3: L3 }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum IfRef { Port(usize), Sub(usize), Svi(u16), Loop(u32) }

#[derive(Clone, PartialEq)]
pub enum LoginMode { None, Line, Local }

#[derive(Clone)]
pub struct Line {
    pub password: Option<String>,
    pub login: LoginMode,
    pub transport: Option<String>, // "ssh", "telnet", "ssh telnet", "all", "none"
    pub exec_timeout: Option<(u32, u32)>,
    pub logging_sync: bool,
    pub access_class: Option<String>,
    pub privilege: Option<u8>,
}
impl Line {
    pub fn new(login: LoginMode) -> Line { Line { password: None, login, transport: None, exec_timeout: None, logging_sync: false, access_class: None, privilege: None } }
}

#[derive(Clone)]
pub struct User { pub name: String, pub privilege: Option<u8>, pub secret: bool, pub pw: String }

#[derive(Clone, PartialEq)]
pub struct StaticRoute { pub net: u32, pub mask: u32, pub nh: Option<u32>, pub iface: Option<String>, pub ad: u8, pub permanent: bool }

#[derive(Clone)]
pub struct DhcpPool { pub name: String, pub network: Option<(u32, u32)>, pub router: Option<u32>, pub dns: Option<u32>, pub domain: Option<String>, pub lease_days: u32 }

#[derive(Clone)]
pub struct DhcpBinding { pub ip: u32, pub mac: Mac, pub pool: String }

#[derive(Clone, Debug, PartialEq)]
pub enum AclProto { Ip, Icmp, Tcp, Udp }
#[derive(Clone, Debug, PartialEq)]
pub enum PortMatch { Any, Eq(u16), Neq(u16), Gt(u16), Lt(u16), Range(u16, u16) }
#[derive(Clone, Debug)]
pub struct AclEntry {
    pub seq: u32,
    pub permit: bool,
    pub proto: AclProto,
    pub src: (u32, u32), // addr, wildcard
    pub sport: PortMatch,
    pub dst: (u32, u32),
    pub dport: PortMatch,
    pub extended: bool,
    pub established: bool,
    pub icmp_type: Option<String>,
    pub log: bool,
    pub remark: Option<String>,
    pub hits: u64,
}
#[derive(Clone)]
pub struct Acl { pub name: String, pub extended: bool, pub named: bool, pub entries: Vec<AclEntry> }

#[derive(Clone)]
pub struct OspfNet { pub net: u32, pub wildcard: u32, pub area: u32 }
#[derive(Clone)]
pub struct Ospf {
    pub pid: u32,
    pub router_id: Option<u32>,
    pub networks: Vec<OspfNet>,
    pub passive: Vec<String>,
    pub passive_default: bool,
    pub default_originate: bool,
    pub auto_cost_ref: Option<u32>,
}

#[derive(Clone)]
pub struct NatPool { pub name: String, pub start: u32, pub end: u32, pub mask: u32 }
#[derive(Clone)]
pub struct NatRule { pub acl: String, pub pool: Option<String>, pub iface: Option<String>, pub overload: bool }
#[derive(Clone)]
pub struct NatStatic { pub local: u32, pub global: u32 }

#[derive(Clone, Copy, PartialEq)]
pub enum StpMode { Pvst, Rapid }

#[derive(Clone)]
pub struct DevCfg {
    pub hostname: String,
    pub enable_secret: Option<String>,
    pub enable_password: Option<String>,
    pub pw_encryption: bool,
    pub banner_motd: Option<String>,
    pub banner_login: Option<String>,
    pub domain: Option<String>,
    pub domain_lookup: bool,
    pub name_servers: Vec<u32>,
    pub ip_routing: bool,
    pub default_gateway: Option<u32>,
    pub routes: Vec<StaticRoute>,
    pub users: Vec<User>,
    pub con: Line,
    pub aux: Line,
    pub vty: Vec<Line>, // 16 lines, 0-15
    pub vty_count: usize, // 5 (0-4) unless "line vty 5 15" touched
    pub rsa_bits: Option<u32>,
    pub ssh_version: Option<u8>,
    pub errdisable_causes: Vec<String>,
    pub errdisable_interval: Option<u32>,
    pub ssh_timeout: Option<u32>,
    pub ssh_retries: Option<u32>,
    pub vlans: BTreeMap<u16, String>,
    pub vlan_shut: Vec<u16>,
    pub stp_mode: StpMode,
    pub stp_prio: BTreeMap<u16, u16>,
    pub stp_root: BTreeMap<u16, String>, // remembers "root primary"/"root secondary" (ios turns it into priority)
    pub portfast_default: bool,
    pub bpduguard_default: bool,
    pub vtp_mode: String,
    pub vtp_domain: Option<String>,
    pub vtp_password: Option<String>,
    pub dhcp_pools: Vec<DhcpPool>,
    pub dhcp_excluded: Vec<(u32, u32)>,
    pub acls: BTreeMap<String, Acl>,
    pub cdp_run: bool,
    pub ospf: Vec<Ospf>,
    pub nat_pools: Vec<NatPool>,
    pub nat_rules: Vec<NatRule>,
    pub nat_static: Vec<NatStatic>,
    pub login_block: Option<(u32, u32, u32)>,
    pub min_pw_len: Option<u32>,
    pub clock_tz: Option<String>,
    pub log_buffered: bool,
    pub http_server: bool,
}

#[derive(Clone)]
pub struct MacEntry { pub vlan: u16, pub mac: Mac, pub port: usize, pub stat: bool, pub sticky: bool, pub t: u64 }
#[derive(Clone)]
pub struct ArpEntry { pub ip: u32, pub mac: Mac, pub iface: IfRef, pub t: u64 }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum StpRole { Root, Desg, Altn, Back, Disabled }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum StpState { Blocking, Listening, Learning, Forwarding }

#[derive(Clone)]
pub struct StpPort {
    pub role: StpRole,
    pub state: StpState,
    pub since: u64,
    // best BPDU heard on this port
    pub rx: Option<(crate::net::Bpdu, u64)>,
}
#[derive(Clone)]
pub struct StpInst {
    pub vlan: u16,
    pub root: (u16, Mac),
    pub root_cost: u32,
    pub root_port: Option<usize>,
    pub ports: BTreeMap<usize, StpPort>,
    pub tc_until: u64,
}

#[derive(Clone)]
pub struct HostCfg { pub dhcp: bool, pub ip: u32, pub mask: u32, pub gw: u32, pub dns: u32, pub dhcp_status: String, pub xid: u32 }

#[derive(Clone)]
pub struct Device {
    pub id: usize,
    pub kind: Kind,
    pub base_mac: Mac,
    pub ports: Vec<Port>,
    pub subifs: Vec<SubIf>,
    pub svis: Vec<Svi>,
    pub loopbacks: Vec<Loopback>,
    pub cfg: DevCfg,
    pub startup: Option<String>,
    pub mac_table: Vec<MacEntry>,
    pub arp: Vec<ArpEntry>,
    pub pending: Vec<(u32, IfRef, Option<crate::net::Ipv4>, u64)>,
    pub stp: BTreeMap<u16, StpInst>,
    pub host: HostCfg,
    pub dhcp_bindings: Vec<DhcpBinding>,
    pub nat_table: Vec<(u32, u16, u32, u16, u64)>, // inside local ip/port, inside global ip/port
    pub booted_at: u64,
    pub config_changed: bool,
}

pub fn host_default() -> HostCfg { HostCfg { dhcp: false, ip: 0, mask: 0, gw: 0, dns: 0, dhcp_status: String::new(), xid: 0 } }

impl Device {
    pub fn new(id: usize, kind: Kind, name: &str, base_mac: Mac) -> Device {
        let mut ports = vec![];
        let mut mac = base_mac;
        let mut next_mac = || { mac[5] = mac[5].wrapping_add(1); if mac[5] == 0 { mac[4] = mac[4].wrapping_add(1); } mac };
        match kind {
            Kind::Router => {
                for i in 0..3 { ports.push(Port::new(&format!("GigabitEthernet0/{}", i), &format!("Gig0/{}", i), true, next_mac(), false)); }
            }
            Kind::Switch | Kind::L3Switch => {
                for i in 1..=24 { ports.push(Port::new(&format!("FastEthernet0/{}", i), &format!("Fa0/{}", i), false, next_mac(), true)); }
                for i in 1..=2 { ports.push(Port::new(&format!("GigabitEthernet0/{}", i), &format!("Gig0/{}", i), true, next_mac(), true)); }
            }
            _ => {
                let mut p = Port::new("FastEthernet0", "Fa0", false, next_mac(), false);
                p.shutdown = false;
                ports.push(p);
            }
        }
        if kind == Kind::Switch { for p in ports.iter_mut() { p.encap = Encap::Dot1q; } }
        let mut vlans = BTreeMap::new();
        if kind.is_switch() {
            vlans.insert(1, "default".to_string());
            vlans.insert(1002, "fddi-default".to_string());
            vlans.insert(1003, "token-ring-default".to_string());
            vlans.insert(1004, "fddinet-default".to_string());
            vlans.insert(1005, "trnet-default".to_string());
        }
        let mut svis = vec![];
        if kind.is_switch() { svis.push(Svi { vlan: 1, l3: L3 { shutdown: true, ..Default::default() }, line_up: false }); }
        let cfg = DevCfg {
            hostname: name.to_string(),
            enable_secret: None, enable_password: None, pw_encryption: false, banner_motd: None, banner_login: None,
            domain: None, domain_lookup: true, name_servers: vec![], ip_routing: kind == Kind::Router, default_gateway: None,
            routes: vec![], users: vec![],
            con: Line::new(LoginMode::None), aux: Line::new(LoginMode::None),
            vty: (0..16).map(|_| Line::new(LoginMode::Line)).collect(), vty_count: 5,
            rsa_bits: None, ssh_version: None, errdisable_causes: vec![], errdisable_interval: None, ssh_timeout: None, ssh_retries: None,
            vlans, vlan_shut: vec![], stp_mode: StpMode::Pvst, stp_prio: BTreeMap::new(), stp_root: BTreeMap::new(),
            portfast_default: false, bpduguard_default: false, vtp_mode: "server".into(), vtp_domain: None, vtp_password: None,
            dhcp_pools: vec![], dhcp_excluded: vec![], acls: BTreeMap::new(), cdp_run: kind != Kind::Router, ospf: vec![],
            nat_pools: vec![], nat_rules: vec![], nat_static: vec![], login_block: None, min_pw_len: None, clock_tz: None,
            log_buffered: false, http_server: false,
        };
        Device {
            id, kind, base_mac, ports, subifs: vec![], svis, loopbacks: vec![], cfg, startup: None,
            mac_table: vec![], arp: vec![], pending: vec![], stp: BTreeMap::new(), host: host_default(),
            dhcp_bindings: vec![], nat_table: vec![], booted_at: 0, config_changed: false,
        }
    }

    pub fn name(&self) -> &str { &self.cfg.hostname }

    pub fn find_port(&self, name: &str) -> Option<usize> {
        let (t, n) = split_ifname(name)?;
        self.ports.iter().position(|p| {
            let (pt, pn) = split_ifname(&p.name).unwrap();
            pt == t && pn == n
        })
    }

    pub fn l3_mut(&mut self, r: IfRef) -> Option<&mut L3> {
        match r {
            IfRef::Port(i) => self.ports.get_mut(i).map(|p| &mut p.l3),
            IfRef::Sub(i) => self.subifs.get_mut(i).map(|s| &mut s.l3),
            IfRef::Svi(v) => self.svis.iter_mut().find(|s| s.vlan == v).map(|s| &mut s.l3),
            IfRef::Loop(n) => self.loopbacks.iter_mut().find(|l| l.num == n).map(|l| &mut l.l3),
        }
    }
    pub fn l3(&self, r: IfRef) -> Option<&L3> {
        match r {
            IfRef::Port(i) => self.ports.get(i).map(|p| &p.l3),
            IfRef::Sub(i) => self.subifs.get(i).map(|s| &s.l3),
            IfRef::Svi(v) => self.svis.iter().find(|s| s.vlan == v).map(|s| &s.l3),
            IfRef::Loop(n) => self.loopbacks.iter().find(|l| l.num == n).map(|l| &l.l3),
        }
    }
    pub fn if_name(&self, r: IfRef) -> String {
        match r {
            IfRef::Port(i) => self.ports[i].name.clone(),
            IfRef::Sub(i) => format!("{}.{}", self.ports[self.subifs[i].parent].name, self.subifs[i].num),
            IfRef::Svi(v) => format!("Vlan{}", v),
            IfRef::Loop(n) => format!("Loopback{}", n),
        }
    }
    pub fn if_mac(&self, r: IfRef) -> Mac {
        match r {
            IfRef::Port(i) => self.ports[i].mac,
            IfRef::Sub(i) => self.ports[self.subifs[i].parent].mac,
            IfRef::Svi(_) | IfRef::Loop(_) => self.base_mac,
        }
    }
    // All L3 interfaces that exist (have an L3 personality right now).
    pub fn l3_ifaces(&self) -> Vec<IfRef> {
        let mut v = vec![];
        for (i, p) in self.ports.iter().enumerate() { if !p.switchport { v.push(IfRef::Port(i)); } }
        for i in 0..self.subifs.len() { v.push(IfRef::Sub(i)); }
        for s in &self.svis { v.push(IfRef::Svi(s.vlan)); }
        for l in &self.loopbacks { v.push(IfRef::Loop(l.num)); }
        v
    }
    // Is this L3 interface up/up right now?
    pub fn l3_up(&self, r: IfRef) -> bool {
        match r {
            IfRef::Port(i) => { let p = &self.ports[i]; !p.switchport && p.line_up }
            IfRef::Sub(i) => { let s = &self.subifs[i]; !s.l3.shutdown && self.ports[s.parent].line_up }
            IfRef::Svi(v) => self.svis.iter().any(|s| s.vlan == v && !s.l3.shutdown && s.line_up),
            IfRef::Loop(n) => self.loopbacks.iter().any(|l| l.num == n && !l.l3.shutdown),
        }
    }
    pub fn owns_ip(&self, ip: u32) -> Option<IfRef> {
        if self.kind.is_host() { return if self.host.ip == ip && ip != 0 { Some(IfRef::Port(0)) } else { None }; }
        for r in self.l3_ifaces() {
            if let Some(l) = self.l3(r) {
                if l.ip.map(|x| x.0) == Some(ip) || l.secondary.iter().any(|x| x.0 == ip) { return Some(r); }
            }
        }
        None
    }
    pub fn all_ips(&self) -> Vec<(IfRef, u32, u32)> {
        if self.kind.is_host() { return if self.host.ip != 0 { vec![(IfRef::Port(0), self.host.ip, self.host.mask)] } else { vec![] }; }
        let mut v = vec![];
        for r in self.l3_ifaces() {
            if let Some(l) = self.l3(r) {
                if let Some((ip, m)) = l.ip { v.push((r, ip, m)); }
                for (ip, m) in &l.secondary { v.push((r, *ip, *m)); }
            }
        }
        v
    }
    pub fn vlan_exists(&self, v: u16) -> bool { self.cfg.vlans.contains_key(&v) }
    pub fn routes_enabled(&self) -> bool {
        match self.kind { Kind::Router => true, Kind::L3Switch => self.cfg.ip_routing, _ => false }
    }
    pub fn stp_bridge_prio(&self, vlan: u16) -> u16 {
        self.cfg.stp_prio.get(&vlan).copied().unwrap_or(32768).wrapping_add(vlan)
    }
}

// "GigabitEthernet0/1" / "gi0/1" / "g 0/1" -> ("gigabitethernet", "0/1"). Also vlan, loopback.
pub fn split_ifname(s: &str) -> Option<(&'static str, String)> {
    let s = s.trim();
    let idx = s.find(|c: char| c.is_ascii_digit())?;
    let (t, n) = s.split_at(idx);
    let t = t.trim().to_ascii_lowercase();
    let n: String = n.chars().filter(|c| !c.is_whitespace()).collect();
    if t.is_empty() { return None; }
    let full: &'static str = if "fastethernet".starts_with(&t) { "fastethernet" }
        else if "gigabitethernet".starts_with(&t) { "gigabitethernet" }
        else if "vlan".starts_with(&t) && t.len() >= 1 { "vlan" }
        else if "loopback".starts_with(&t) { "loopback" }
        else if "port-channel".starts_with(&t) && t.len() >= 2 { "port-channel" }
        else { return None };
    // "g"/"f"/"l"/"v" ambiguity is fine here: only these types exist.
    Some((full, n))
}
pub fn canonical_type(t: &str) -> &'static str {
    match t { "fastethernet" => "FastEthernet", "gigabitethernet" => "GigabitEthernet", "vlan" => "Vlan", "loopback" => "Loopback", _ => "Port-channel" }
}
pub fn short_name(full: &str) -> String {
    full.replace("GigabitEthernet", "Gig").replace("FastEthernet", "Fa").replace("Loopback", "Lo")
}
pub fn short_name2(full: &str) -> String {
    full.replace("GigabitEthernet", "Gi").replace("FastEthernet", "Fa").replace("Loopback", "Lo")
}
