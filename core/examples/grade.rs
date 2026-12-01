// Builds scenario topologies, prints their compact text, and grades empty vs solved networks.
// usage: grade <scenario.json> <build-name> [solve]
use netsim::{sim::*, device::Kind, cli, compact, grade, util::parse_ip};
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

fn routes(solve: bool) -> Sim {
    let mut s = Sim::new();
    let isp = s.add_device(Kind::Router, "ISP").unwrap();
    let edge = s.add_device(Kind::Router, "YARD-EDGE").unwrap();
    let da = s.add_device(Kind::Router, "DOCK-A").unwrap();
    let db = s.add_device(Kind::Router, "DOCK-B").unwrap();
    let swa = s.add_device(Kind::Switch, "SW-A").unwrap();
    let swb = s.add_device(Kind::Switch, "SW-B").unwrap();
    let a1 = s.add_device(Kind::Pc, "Dispatch-1").unwrap();
    let a2 = s.add_device(Kind::Pc, "Dispatch-2").unwrap();
    let b1 = s.add_device(Kind::Laptop, "Forklift-Tab").unwrap();
    let web = s.add_device(Kind::Server, "TRACK-WEB").unwrap();
    link(&mut s, isp, "g0/0", edge, "g0/0"); link(&mut s, isp, "g0/1", web, "fa0");
    link(&mut s, edge, "g0/1", da, "g0/0"); link(&mut s, edge, "g0/2", db, "g0/0");
    link(&mut s, da, "g0/1", swa, "g0/1"); link(&mut s, db, "g0/1", swb, "g0/1");
    link(&mut s, a1, "fa0", swa, "fa0/1"); link(&mut s, a2, "fa0", swa, "fa0/2"); link(&mut s, b1, "fa0", swb, "fa0/1");
    // the ISP side is given
    cmds(&mut s, isp, &["", "en", "conf t", "int g0/0", "ip add 45.83.14.17 255.255.255.252", "no shut", "int g0/1", "ip add 45.83.20.1 255.255.255.0", "no shut", "exit", "ip route 10.36.0.0 255.255.0.0 45.83.14.18", "end"]);
    { let h = &mut s.devm(web).host; h.ip = parse_ip("45.83.20.10").unwrap(); h.mask = 0xffffff00; h.gw = parse_ip("45.83.20.1").unwrap(); }
    if solve {
        let base = ["enable secret Tr4ilerHitch!", "service password-encryption", "banner motd #Corsair Freight - authorized access only#", "line con 0", "password Dock5ide", "login", "exit"];
        let mut e: Vec<&str> = vec!["", "en", "conf t"]; e.extend(base.iter());
        e.extend(["int g0/0", "description Uplink to ISP", "ip add 45.83.14.18 255.255.255.252", "no shut",
            "int g0/1", "description Link to DOCK-A", "ip add 10.36.255.9 255.255.255.252", "no shut",
            "int g0/2", "description Link to DOCK-B", "ip add 10.36.255.13 255.255.255.252", "no shut", "exit",
            "ip route 10.36.40.64 255.255.255.192 10.36.255.10", "ip route 10.36.72.128 255.255.255.128 10.36.255.14", "ip route 0.0.0.0 0.0.0.0 45.83.14.17", "end"]);
        cmds(&mut s, edge, &e);
        let mut a: Vec<&str> = vec!["", "en", "conf t"]; a.extend(base.iter());
        a.extend(["int g0/0", "description Link to YARD-EDGE", "ip add 10.36.255.10 255.255.255.252", "no shut", "int g0/1", "ip add 10.36.40.126 255.255.255.192", "no shut", "exit", "ip route 0.0.0.0 0.0.0.0 10.36.255.9", "end"]);
        cmds(&mut s, da, &a);
        let mut b: Vec<&str> = vec!["", "en", "conf t"]; b.extend(base.iter());
        b.extend(["int g0/0", "description Link to YARD-EDGE", "ip add 10.36.255.14 255.255.255.252", "no shut", "int g0/1", "ip add 10.36.72.254 255.255.255.128", "no shut", "exit", "ip route 0.0.0.0 0.0.0.0 10.36.255.13", "end"]);
        cmds(&mut s, db, &b);
        for (h, ip, m, gw) in [(a1, "10.36.40.65", 0xffffffc0u32, "10.36.40.126"), (a2, "10.36.40.66", 0xffffffc0, "10.36.40.126"), (b1, "10.36.72.129", 0xffffff80, "10.36.72.254")] {
            let x = &mut s.devm(h).host; x.ip = parse_ip(ip).unwrap(); x.mask = m; x.gw = parse_ip(gw).unwrap();
        }
        run(&mut s, 40);
    }
    s
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let sc = std::fs::read_to_string(&args[1]).unwrap();
    let solve = args.get(3).map(|x| x == "solve").unwrap_or(false);
    let s = match args[2].as_str() { "live" => compact::import(&std::fs::read_to_string("/tmp/claude-1001/live.txt").unwrap()).unwrap(), "intervlan" => intervlan(solve), "routes" => routes(solve), x => panic!("unknown build {}", x) };
    if !solve && args[2] != "live" { std::fs::write("/tmp/claude-1001/topo.txt", compact::export(&s)).ok(); }
    if std::env::var("NSDEBUG").is_ok() {
        for (f, t) in std::env::var("NSDEBUG").unwrap().split(';').filter_map(|x| x.split_once('>')) {
            let d = grade::find_dev(&s, f).unwrap(); let ip = parse_ip(t).unwrap();
            println!("{} -> {}: {:?}", f, t, netsim::jobs::reach(&s, d, ip));
        }
        for n in ["DOCK-A", "YARD-EDGE"] { let d = grade::find_dev(&s, n).unwrap(); println!("{}", netsim::show::running_config(&s, d, true).lines().filter(|l| l.contains("ip route") || l.contains("ip address") || l.starts_with("interface G") || l.contains("shutdown")).collect::<Vec<_>>().join("\n")); }
    }
    let (score, max, items) = grade::grade(&s, &sc).unwrap();
    println!("{} / {}", score, max);
    for it in items { println!("{} {:>4} {:<55} {}", if it.ok { "PASS" } else { "FAIL" }, it.points, it.label, it.detail); }
}
