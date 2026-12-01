// Builds scenario topologies, prints their compact text, and grades empty vs solved networks.
// usage: grade <scenario.json> <build-name> [solve]
use netsim::{sim::*, device::Kind, cli, compact, grade};
fn cmds(s: &mut Sim, id: usize, lines: &[&str]) { for l in lines { cli::console_input(s, id, l); } s.consoles[id].out.clear(); }
fn run(s: &mut Sim, secs: u64) { let t = s.now + secs * SEC; s.run_until(t); }
fn link(s: &mut Sim, a: usize, pa: &str, b: usize, pb: &str) { let ia = s.dev(a).find_port(pa).unwrap(); let ib = s.dev(b).find_port(pb).unwrap(); s.connect(a, ia, b, ib).unwrap(); }
fn dhcp_pc(s: &mut Sim, id: usize) { s.devm(id).host.dhcp = true; }

fn intervlan(solve: bool) -> Sim {
    let mut s = Sim::new();
    let r = s.add_device(Kind::Router, "R1").unwrap();
    let sw = s.add_device(Kind::Switch, "SW1").unwrap();
    let a = s.add_device(Kind::Pc, "Staff-PC1").unwrap();
    let b = s.add_device(Kind::Pc, "Staff-PC2").unwrap();
    let g = s.add_device(Kind::Laptop, "Guest-LT1").unwrap();
    link(&mut s, r, "g0/0", sw, "g0/1"); link(&mut s, a, "fa0", sw, "fa0/1"); link(&mut s, b, "fa0", sw, "fa0/2"); link(&mut s, g, "fa0", sw, "fa0/11");
    for h in [a, b, g] { dhcp_pc(&mut s, h); }
    if solve {
        cmds(&mut s, sw, &["", "en", "conf t", "enable secret Br4nch!", "vlan 10", "name Staff", "vlan 20", "name Guest", "vlan 99", "name Management",
            "int range fa0/1-2", "sw mo acc", "sw acc vl 10", "int fa0/11", "sw mo acc", "sw acc vl 20",
            "int g0/1", "sw mo tr", "sw tr nat vl 99", "sw nonego", "int range fa0/12-24", "shut",
            "int vlan 99", "ip add 192.168.99.2 255.255.255.0", "no shut", "exit", "ip default-gateway 192.168.99.1", "end"]);
        cmds(&mut s, r, &["", "en", "conf t", "enable secret Br4nch!", "int g0/0", "no shut",
            "int g0/0.10", "enc dot1q 10", "ip add 192.168.10.1 255.255.255.0",
            "int g0/0.20", "enc dot1q 20", "ip add 192.168.20.1 255.255.255.0",
            "int g0/0.99", "enc dot1q 99 native", "ip add 192.168.99.1 255.255.255.0", "exit",
            "ip dhcp excluded-address 192.168.10.1 192.168.10.10", "ip dhcp excluded-address 192.168.20.1 192.168.20.10",
            "ip dhcp pool STAFF", "network 192.168.10.0 255.255.255.0", "default-router 192.168.10.1", "dns-server 192.168.10.1",
            "ip dhcp pool GUEST", "network 192.168.20.0 255.255.255.0", "default-router 192.168.20.1", "dns-server 192.168.20.1", "end"]);
        run(&mut s, 40);
        for h in [a, b, g] { cmds(&mut s, h, &["ipconfig /renew"]); }
        run(&mut s, 10);
    }
    s
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let sc = std::fs::read_to_string(&args[1]).unwrap();
    let solve = args.get(3).map(|x| x == "solve").unwrap_or(false);
    let s = match args[2].as_str() { "intervlan" => intervlan(solve), x => panic!("unknown build {}", x) };
    if !solve { std::fs::write("/tmp/claude-1001/topo.txt", compact::export(&s)).ok(); }
    let (score, max, items) = grade::grade(&s, &sc).unwrap();
    println!("{} / {}", score, max);
    for it in items { println!("{} {:>4} {:<55} {}", if it.ok { "PASS" } else { "FAIL" }, it.points, it.label, it.detail); }
}
