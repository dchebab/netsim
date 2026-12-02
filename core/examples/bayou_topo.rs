// Prints the compact text for the Bayou Animal Clinic practice topology (R1, S1, PC-FRONT, PC-LAB, Visitor), no config.
// usage: bayou_topo > text; or `bayou_topo <scenario.json> solve|empty` to apply the answer key and grade it; then pack with deflate-raw + base64url and prefix "ns1." (see web/app.js makeCode).
use netsim::{sim::*, device::Kind, compact, cli, grade};
fn run(s: &mut Sim, secs: u64) { let t = s.now + secs * SEC; s.run_until(t); }
fn cmds(s: &mut Sim, id: usize, l: &[&str]) { for x in l { cli::console_input(s, id, x); } s.consoles[id].out.clear(); }
fn main() {
    let mut s = Sim::new();
    let r = s.add_device(Kind::Router, "R1").unwrap();
    let sw = s.add_device(Kind::Switch, "S1").unwrap();
    let a = s.add_device(Kind::Pc, "PC-FRONT").unwrap();
    let b = s.add_device(Kind::Pc, "PC-LAB").unwrap();
    let v = s.add_device(Kind::Laptop, "Visitor").unwrap();
    let c = |s: &mut Sim, x, px: &str, y, py: &str| { let ix = s.dev(x).find_port(px).unwrap(); let iy = s.dev(y).find_port(py).unwrap(); s.connect(x, ix, y, iy).unwrap(); };
    c(&mut s, r, "g0/1", sw, "g0/1"); c(&mut s, a, "fa0", sw, "fa0/6"); c(&mut s, b, "fa0", sw, "fa0/12"); c(&mut s, v, "fa0", sw, "fa0/18");
    if let Some(path) = std::env::args().nth(1) {
        if std::env::args().nth(2).as_deref() == Some("solve") {
            s.devm(a).host.dhcp = true; s.devm(b).host.dhcp = true;
            let mut sh = vec!["", "en", "conf t", "hostname BAYOU-S1", "vlan 30", "name FRONT", "vlan 40", "name LAB", "vlan 50", "name GUEST", "vlan 88", "name MGMT",
                "int fa0/6", "sw mo acc", "sw acc vl 30", "int fa0/12", "sw mo acc", "sw acc vl 40", "switchport port-security", "switchport port-security maximum 1", "switchport port-security mac-address sticky", "switchport port-security violation shutdown",
                "int fa0/18", "sw mo acc", "sw acc vl 50", "int g0/1", "sw mo tr", "sw tr allowed vlan 30,40,50,88", "sw tr native vlan 88",
                "int vlan 88", "ip add 192.168.88.6 255.255.255.248", "no shut", "exit", "ip default-gateway 192.168.88.1",
                "enable secret Cl1n1c", "service password-encryption", "banner motd #Authorized staff only#"].into_iter().map(String::from).collect::<Vec<_>>();
            for r in [(1, 5), (7, 11), (13, 17), (19, 24)] { sh.push(format!("int range fa0/{}-{}", r.0, r.1)); sh.push("shut".into()); }
            sh.push("int g0/2".into()); sh.push("shut".into()); sh.push("end".into());
            let sh: Vec<&str> = sh.iter().map(|x| x.as_str()).collect();
            cmds(&mut s, sw, &sh);
            cmds(&mut s, r, &["", "en", "conf t", "hostname BAYOU-R1", "int g0/1", "no shut", "int g0/1.30", "encapsulation dot1Q 30", "ip add 192.168.30.1 255.255.255.0",
                "int g0/1.40", "encapsulation dot1Q 40", "ip add 192.168.40.1 255.255.255.192", "int g0/1.50", "encapsulation dot1Q 50", "ip add 192.168.50.1 255.255.255.224",
                "ip access-list extended GUEST-IN", "deny ip 192.168.50.0 0.0.0.31 192.168.40.0 0.0.0.63", "permit ip any any", "exit", "int g0/1.50", "ip access-group GUEST-IN in",
                "int g0/1.88", "encapsulation dot1Q 88 native", "ip add 192.168.88.1 255.255.255.248", "exit",
                "ip dhcp excluded-address 192.168.30.1 192.168.30.10", "ip dhcp excluded-address 192.168.40.1 192.168.40.10",
                "ip dhcp pool FRONT", "network 192.168.30.0 255.255.255.0", "default-router 192.168.30.1", "dns-server 1.1.1.1",
                "ip dhcp pool LAB", "network 192.168.40.0 255.255.255.192", "default-router 192.168.40.1", "dns-server 1.1.1.1", "exit",
                "ip domain-name bayou.vet", "username vet secret Bayou#26", "crypto key generate rsa modulus 1024", "line vty 0 4", "login local", "transport input ssh", "exit",
                "enable secret Cl1n1c", "service password-encryption", "banner motd #Authorized staff only#", "end"]);
            s.devm(v).host.ip = netsim::util::parse_ip("192.168.50.30").unwrap(); s.devm(v).host.mask = 0xffffffe0; s.devm(v).host.gw = netsim::util::parse_ip("192.168.50.1").unwrap();
            run(&mut s, 40); for h in [a, b] { cmds(&mut s, h, &["ipconfig /renew"]); } run(&mut s, 10);
        }
        let sc = std::fs::read_to_string(path).unwrap();
        let (sco, max, items) = grade::grade(&s, &sc).unwrap();
        println!("score {} / {}", sco, max);
        for o in items.iter().filter(|o| !o.ok) { println!("FAIL {} :: {}", o.label, o.detail); }
        return;
    }
    print!("{}#L 0:30,10;1:30,28;2:12,48;3:30,48;4:48,48\n", compact::export(&s));
}
