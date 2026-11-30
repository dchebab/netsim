use netsim::{sim::*, device::Kind, cli, compact};
fn main() {
    let mut s = Sim::new();
    let r = s.add_device(Kind::Router, "HQ-R1").unwrap();
    let sw = s.add_device(Kind::Switch, "HQ-S1").unwrap();
    let p1 = s.add_device(Kind::Pc, "PC1").unwrap();
    let c = |s: &mut Sim, a, pa: &str, b, pb: &str| { let ia = s.dev(a).find_port(pa).unwrap(); let ib = s.dev(b).find_port(pb).unwrap(); s.connect(a, ia, b, ib).unwrap(); };
    c(&mut s, r, "g0/1", sw, "g0/1"); c(&mut s, p1, "fa0", sw, "fa0/1");
    for l in ["", "en", "conf t", "int g0/1", "no shut", "int g0/1.10", "encapsulation dot1Q 10", "ip add 192.168.10.1 255.255.255.0", "ip domain-name hq.local", "username admin secret Cisco123", "crypto key generate rsa modulus 1024", "line vty 0 4", "login local", "transport input ssh", "end", "wr"] { cli::console_input(&mut s, r, l); }
    for l in ["", "en", "conf t", "vlan 10", "name Sales", "int fa0/1", "sw mo acc", "sw acc vl 10", "spanning-tree portfast", "int g0/1", "sw mo tr", "end"] { cli::console_input(&mut s, sw, l); }
    s.devm(p1).host.ip = 0xC0A80A0A; s.devm(p1).host.mask = 0xffffff00; s.devm(p1).host.gw = 0xC0A80A01;
    let code = compact::export(&s);
    println!("{}", compact::unsqueeze(&code));
    println!("raw {} bytes, squeezed {} bytes", compact::unsqueeze(&code).len(), code.len());
    std::fs::write("/tmp/claude-1001/-home-ubuntu-secure-browser/ca05555f-6dad-4f2a-9c47-7a33e04a8cad/scratchpad/code.txt", &code).unwrap();
    let n = compact::import(&code).unwrap();
    let a = netsim::show::running_config(&s, r, true); let b = netsim::show::running_config(&n, r, true);
    println!("router roundtrip identical: {}", a == b);
    let a = netsim::show::running_config(&s, sw, true); let b = netsim::show::running_config(&n, sw, true);
    println!("switch roundtrip identical: {}", a == b);
    println!("startup kept: {}", n.dev(r).startup.is_some());
}
