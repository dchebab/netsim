// Panic fuzzer: random CLI lines built from the command table, truncated/no-prefixed, in every mode.
use netsim::{sim::*, device::Kind, cli, cmds};
use std::panic::{catch_unwind, AssertUnwindSafe};
struct Rng(u64);
impl Rng { fn n(&mut self, m: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % m as u64) as usize } }
fn fill(r: &mut Rng, tok: &str) -> String {
    let ifs = ["g0/0", "g0/1", "fa0/1", "fa0/24", "g0/1.10", "vlan 1", "vlan 10", "lo0", "g0/9", "fa0/0", "vlan 4095", "g0/0.0"];
    let ips = ["10.0.0.1", "255.255.255.0", "0.0.0.0", "255.255.255.255", "192.168.1.1", "1.2.3.4", "999.1.1.1", "10.0.0.2", "0.0.0.255", "224.0.0.1"];
    let words = ["x", "10", "ACL", "a", "100", "1", "NAT", "POOL", "", "-1", "0", "99999999999"];
    match tok {
        "<A.B.C.D>" => ips[r.n(ips.len())].into(),
        "<IF>" => ifs[r.n(ifs.len())].into(),
        "<RANGE>" => ["fa0/1 - 3", "fa0/1 - 24", "g0/1 , fa0/2", "fa0/5 - 1", "fa0/1-3", "g0/0 - 2", "vlan 1 - 3"][r.n(7)].into(),
        "<VLIST>" => ["10", "1-5", "10,20", "1,2,3-9", "0", "4095", "5-1", "1-4094", "10,"][r.n(9)].into(),
        "<H.H.H>" => ["0001.0002.0003", "ffff.ffff.ffff", "0000.0000.0000", "1.2.3"][r.n(4)].into(),
        "<LINE>" => ["permit ip any any", "deny tcp any host 1.2.3.4 eq 22", "permit 10.0.0.0 0.0.0.255", "ip any any", "x y z", "permit tcp any any range 1 2", "deny", "permit icmp any any echo", "12345", "0 x"][r.n(10)].into(),
        t if t.starts_with("<") && t.contains('-') => { let b = &t[1..t.len()-1]; let p: Vec<&str> = b.split('-').collect(); let lo: u64 = p[0].parse().unwrap_or(0); let hi: u64 = p[1].parse().unwrap_or(10); [lo, hi, (lo+hi)/2, hi.saturating_add(1), 0][r.n(5)].to_string() }
        _ => words[r.n(words.len())].into(),
    }
}
fn expand(r: &mut Rng, pat: &str) -> String {
    let mut out = vec![];
    for t in pat.split_whitespace() {
        let mut t = t.to_string();
        if t.starts_with('[') { if r.n(2) == 0 { continue; } t = t[1..t.len()-1].to_string(); }
        if t.starts_with('{') { let o: Vec<&str> = t[1..t.len()-1].split('|').collect(); out.push(o[r.n(o.len())].to_string()); continue; }
        out.push(fill(r, &t));
    }
    out.join(" ")
}
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let seed: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let iters: usize = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(20000);
    let mut r = Rng(seed * 2654435761 + 88172645463325252);
    let mut bad = std::collections::BTreeSet::new();
    for kind in [Kind::Router, Kind::Switch, Kind::L3Switch] {
        let mut s = Sim::new();
        let d = s.add_device(kind, "D").unwrap();
        let other = s.add_device(Kind::Switch, "O").unwrap();
        let pc = s.add_device(Kind::Pc, "P").unwrap();
        let (a, b) = (s.dev(d).find_port(if kind == Kind::Router { "g0/1" } else { "fa0/1" }).unwrap(), s.dev(other).find_port("fa0/1").unwrap());
        s.connect(d, a, other, b).unwrap();
        let pp = s.dev(pc).find_port("fa0").unwrap(); let o2 = s.dev(other).find_port("fa0/2").unwrap(); s.connect(pc, pp, other, o2).unwrap();
        for l in ["", "en", "conf t"] { cli::console_input(&mut s, d, l); }
        let pats: Vec<(&str, &str)> = cmds::PATTERNS.to_vec();
        let mut hist: Vec<String> = vec![];
        for i in 0..iters {
            let (m, p) = pats[r.n(pats.len())];
            let _ = m;
            let mut line = expand(&mut r, p);
            match r.n(8) { 0 => line = format!("no {}", line), 1 => { let n = r.n(line.len() + 1); line.truncate(n); } 2 => line = format!("do {}", line), 3 => { line = line.split_whitespace().map(|w| if w.len() > 3 && r.n(2) == 0 { &w[..3] } else { w }).collect::<Vec<_>>().join(" "); } _ => {} }
            if r.n(25) == 0 { line = ["end", "exit", "exit", "show run", "?", "int g0/1", "conf t", "show ip route", "ping 10.0.0.1", "reload", "", "\t", "copy run start", "show spanning-tree", "interface range fa0/1 - 2", "line vty 0 4", "router ospf 1", "vlan 10", "ip dhcp pool X", "ip access-list extended E", "no interface g0/1.10", "show ip int", "show interfaces", "show cdp neighbors", "show port-security"][r.n(25)].into(); }
            hist.push(line.clone());
            let res = catch_unwind(AssertUnwindSafe(|| {
                cli::console_input(&mut s, d, &line);
                if i % 7 == 0 { let t = s.now + 3 * SEC; s.run_until(t); }
                s.consoles[d].out.clear(); s.consoles[other].out.clear(); s.consoles[pc].out.clear();
            }));
            if res.is_err() {
                let n = hist.len(); let ctx: Vec<&String> = hist[n.saturating_sub(4)..].iter().collect();
                bad.insert(format!("{:?} PANIC on {:?} after {:?}", kind, line, &ctx[..ctx.len()-1]));
                break;
            }
        }
    }
    for b in bad { println!("{}", b); }
    println!("done");
}
