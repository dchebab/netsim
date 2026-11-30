use netsim::{sim::*, device::Kind, cli};
fn cmd(s: &mut Sim, id: usize, line: &str) {
    let p = cli::console_prompt(s, id);
    print!("{}{}\n", p, line);
    cli::console_input(s, id, line);
    let o = std::mem::take(&mut s.consoles[id].out);
    print!("{}", o);
}
fn run(s: &mut Sim, secs: u64) { let t = s.now + secs * SEC; s.run_until(t); }
fn flush(s: &mut Sim, id: usize) { let o = std::mem::take(&mut s.consoles[id].out); print!("{}", o); }
fn main() {
    let mut s = Sim::new();
    let r = s.add_device(Kind::Router, "").unwrap();
    let sw = s.add_device(Kind::Switch, "").unwrap();
    let pc1 = s.add_device(Kind::Pc, "").unwrap();
    let pc2 = s.add_device(Kind::Pc, "").unwrap();
    let c = |s: &mut Sim, a, pa: &str, b, pb: &str| { let ia = s.dev(a).find_port(pa).unwrap(); let ib = s.dev(b).find_port(pb).unwrap(); s.connect(a, ia, b, ib).unwrap(); };
    c(&mut s, r, "g0/1", sw, "g0/1"); c(&mut s, pc1, "fa0", sw, "fa0/1"); c(&mut s, pc2, "fa0", sw, "fa0/2");
    for l in ["", "en", "conf t", "hostname HQ-R1", "int g0/1", "no shut", "int g0/1.10", "encapsulation dot1Q 10", "ip add 192.168.10.1 255.255.255.0", "int g0/1.20", "encapsulation dot1Q 20", "ip add 192.168.20.1 255.255.255.0", "end"] { cmd(&mut s, r, l); }
    for l in ["", "enable", "configure terminal", "hostname HQ-S1", "vlan 10", "name Sales", "vlan 20", "name Eng", "interface fa0/1", "switchport mode access", "switchport access vlan 10", "int fa0/2", "sw mo acc", "sw acc vl 20", "int g0/1", "switchport mode trunk", "hostnme x", "end"] { cmd(&mut s, sw, l); }
    netsim::cli::console_input(&mut s, pc1, "x"); s.consoles[pc1].out.clear();
    let set = |s: &mut Sim, id, ip, gw| { let h = &mut s.devm(id).host; h.ip = netsim::util::parse_ip(ip).unwrap(); h.mask = 0xffffff00; h.gw = netsim::util::parse_ip(gw).unwrap(); };
    set(&mut s, pc1, "192.168.10.10", "192.168.10.1"); set(&mut s, pc2, "192.168.20.10", "192.168.20.1");
    println!("--- waiting 35s for STP");
    run(&mut s, 35); flush(&mut s, r); flush(&mut s, sw);
    cmd(&mut s, pc1, "ping 192.168.20.10");
    for _ in 0..12 { run(&mut s, 1); flush(&mut s, pc1); }
    cmd(&mut s, r, "ping 192.168.10.10");
    for _ in 0..12 { run(&mut s, 1); flush(&mut s, r); }
    cmd(&mut s, r, "show ip interface brief");
    cmd(&mut s, r, "show ip route");
    cmd(&mut s, sw, "show vlan brief");
    cmd(&mut s, sw, "show interfaces trunk");
    cmd(&mut s, sw, "show mac address-table");
    cmd(&mut s, sw, "show spanning-tree vlan 10");
    cmd(&mut s, pc1, "tracert 192.168.20.10");
    for _ in 0..12 { run(&mut s, 1); flush(&mut s, pc1); }
}
#[allow(dead_code)]
fn tabs() {}
