// Wire formats: Ethernet frames and the payloads the simulator understands.
use crate::util::*;

#[derive(Clone, Debug, PartialEq)]
pub struct BridgeId { pub prio: u16, pub mac: Mac }
impl BridgeId {
    pub fn key(&self) -> (u16, Mac) { (self.prio, self.mac) }
}

#[derive(Clone, Debug)]
pub struct Bpdu {
    pub vlan: u16,
    pub rapid: bool,
    pub root: BridgeId,
    pub cost: u32,
    pub bridge: BridgeId,
    pub port_id: u16, // (prio << 8) | number, like 128.1 -> 0x8001
    pub tc: bool,
}

#[derive(Clone, Debug)]
pub struct Arp { pub op: u16, pub smac: Mac, pub sip: u32, pub tmac: Mac, pub tip: u32 }

#[derive(Clone, Debug)]
pub enum Icmp {
    EchoReq { id: u16, seq: u16 },
    EchoRep { id: u16, seq: u16 },
    Unreach { code: u8, orig: Box<Ipv4> },  // code 0 net, 1 host, 3 port, 13 admin prohibited
    TimeExceeded { orig: Box<Ipv4> },
}

#[derive(Clone, Debug)]
pub struct Dhcp {
    pub op: u8,          // 1 discover, 2 offer, 3 request, 5 ack, 6 nak, 7 release
    pub xid: u32,
    pub chaddr: Mac,
    pub ciaddr: u32,
    pub yiaddr: u32,
    pub giaddr: u32,
    pub server: u32,
    pub requested: u32,
    pub mask: u32,
    pub router: u32,
    pub dns: u32,
    pub lease: u32,
    pub domain: String,
}

#[derive(Clone, Debug)]
pub enum Udp {
    Dhcp(Dhcp),
    Other { sport: u16, dport: u16 },
}

#[derive(Clone, Debug)]
pub struct Tcp { pub sport: u16, pub dport: u16, pub flags: u8, pub conn: u32, pub data: String }
pub const SYN: u8 = 2; pub const ACK: u8 = 16; pub const RST: u8 = 4; pub const FIN: u8 = 1; pub const PSH: u8 = 8;

#[derive(Clone, Debug)]
pub enum L4 { Icmp(Icmp), Udp(Udp), Tcp(Tcp) }

#[derive(Clone, Debug)]
pub struct Ipv4 { pub src: u32, pub dst: u32, pub ttl: u8, pub l4: L4 }
impl Ipv4 {
    pub fn proto_num(&self) -> u8 { match self.l4 { L4::Icmp(_) => 1, L4::Tcp(_) => 6, L4::Udp(_) => 17 } }
    pub fn ports(&self) -> (u16, u16) {
        match &self.l4 {
            L4::Tcp(t) => (t.sport, t.dport),
            L4::Udp(Udp::Dhcp(d)) => if d.op == 2 || d.op == 5 || d.op == 6 { (67, 68) } else { (68, 67) },
            L4::Udp(Udp::Other { sport, dport }) => (*sport, *dport),
            _ => (0, 0),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Payload {
    Arp(Arp),
    Ip(Ipv4),
    Bpdu(Bpdu),
    Dtp,
    Cdp { device: String, port: String, native_vlan: u16 },
}

#[derive(Clone, Debug)]
pub struct Frame { pub src: Mac, pub dst: Mac, pub vlan: Option<u16>, pub payload: Payload }

impl Frame {
    pub fn proto(&self) -> &'static str {
        match &self.payload {
            Payload::Arp(_) => "ARP",
            Payload::Bpdu(_) => "STP",
            Payload::Dtp => "DTP",
            Payload::Cdp { .. } => "CDP",
            Payload::Ip(ip) => match &ip.l4 {
                L4::Icmp(_) => "ICMP",
                L4::Udp(Udp::Dhcp(_)) => "DHCP",
                L4::Udp(_) => "UDP",
                L4::Tcp(t) => if t.dport == 22 || t.sport == 22 { "SSH" } else if t.dport == 23 || t.sport == 23 { "TELNET" } else { "TCP" },
            },
        }
    }
    pub fn summary(&self) -> String {
        match &self.payload {
            Payload::Arp(a) => if a.op == 1 { format!("Who has {}? Tell {}", ip_str(a.tip), ip_str(a.sip)) } else { format!("{} is at {}", ip_str(a.sip), mac_dotted(&a.smac)) },
            Payload::Bpdu(b) => format!("{} BPDU VLAN {} root {}.{} cost {}", if b.rapid { "RSTP" } else { "STP" }, b.vlan, b.root.prio, mac_dotted(&b.root.mac), b.cost),
            Payload::Dtp => "DTP".into(),
            Payload::Cdp { device, port, .. } => format!("CDP {} {}", device, port),
            Payload::Ip(ip) => {
                let base = format!("{} > {}", ip_str(ip.src), ip_str(ip.dst));
                match &ip.l4 {
                    L4::Icmp(Icmp::EchoReq { .. }) => format!("{} Echo request", base),
                    L4::Icmp(Icmp::EchoRep { .. }) => format!("{} Echo reply", base),
                    L4::Icmp(Icmp::Unreach { .. }) => format!("{} Destination unreachable", base),
                    L4::Icmp(Icmp::TimeExceeded { .. }) => format!("{} Time exceeded", base),
                    L4::Udp(Udp::Dhcp(d)) => format!("{} DHCP {}", base, match d.op { 1 => "Discover", 2 => "Offer", 3 => "Request", 5 => "ACK", 6 => "NAK", _ => "Release" }),
                    L4::Udp(Udp::Other { dport, .. }) => format!("{} UDP port {}", base, dport),
                    L4::Tcp(t) => format!("{} TCP {} > {} [{}]", base, t.sport, t.dport, tcp_flags(t.flags)),
                }
            }
        }
    }
    pub fn layers(&self) -> Vec<String> {
        let mut v = vec![format!("Ethernet II: {} > {}", mac_dotted_upper(&self.src), mac_dotted_upper(&self.dst))];
        if let Some(t) = self.vlan { v.push(format!("802.1Q: VLAN {}", t)); }
        match &self.payload {
            Payload::Ip(ip) => {
                v.push(format!("IPv4: {} > {} TTL {} protocol {}", ip_str(ip.src), ip_str(ip.dst), ip.ttl, ip.proto_num()));
                v.push(self.summary().split_once(' ').map(|x| x.1.to_string()).unwrap_or_default());
            }
            _ => v.push(self.summary()),
        }
        v
    }
}
pub fn tcp_flags(f: u8) -> String {
    let mut o = vec![];
    if f & SYN != 0 { o.push("SYN"); }
    if f & ACK != 0 { o.push("ACK"); }
    if f & FIN != 0 { o.push("FIN"); }
    if f & RST != 0 { o.push("RST"); }
    if f & PSH != 0 { o.push("PSH"); }
    o.join(",")
}
