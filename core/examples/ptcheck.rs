// Builds a full two-site lab and prints the output of every supported command.
// Used to diff Uplink's output against reference IOS text.
use netsim::{sim::*, device::Kind, cli};
fn run(s: &mut Sim, secs: u64) { let t = s.now + secs * SEC; s.run_until(t); }
fn cmd(s: &mut Sim, id: usize, line: &str) {
    let p = cli::console_prompt(s, id);
    println!("@@CMD {} {}", s.dev(id).name(), line);
    print!("{}{}\n", p, line);
    cli::console_input(s, id, line);
    for _ in 0..6 { run(s, 1); }
    let o = std::mem::take(&mut s.consoles[id].out);
    print!("{}", o);
}
fn cfg(s: &mut Sim, id: usize, lines: &str) { for l in lines.lines() { let l = l.trim(); if !l.is_empty() { cli::console_input(s, id, l); } } s.consoles[id].out.clear(); }
fn main() {
    let mut s = Sim::new();
    let r1 = s.add_device(Kind::Router, "HQ-R1").unwrap();
    let r2 = s.add_device(Kind::Router, "BR-R2").unwrap();
    let sw = s.add_device(Kind::Switch, "HQ-SW1").unwrap();
    let pa = s.add_device(Kind::Pc, "PC-Sales").unwrap();
    let pb = s.add_device(Kind::Pc, "PC-HR").unwrap();
    let pc = s.add_device(Kind::Pc, "PC-Branch").unwrap();
    let c = |s: &mut Sim, a, x: &str, b, y: &str| { let ia = s.dev(a).find_port(x).unwrap(); let ib = s.dev(b).find_port(y).unwrap(); s.connect(a, ia, b, ib).unwrap(); };
    c(&mut s, r1, "g0/0", r2, "g0/0"); c(&mut s, r1, "g0/1", sw, "g0/1"); c(&mut s, r2, "g0/1", pc, "fa0");
    c(&mut s, pa, "fa0", sw, "fa0/2"); c(&mut s, pb, "fa0", sw, "fa0/3");
    for id in [r1, r2, sw] { cli::console_input(&mut s, id, ""); s.consoles[id].out.clear(); }
    cfg(&mut s, r1, "en\nconf t\nhostname HQ-R1\nenable secret Class123\nservice password-encryption\nno ip domain-lookup\nip domain-name lab.local\nusername admin secret Admin123\ncrypto key generate rsa general-keys modulus 1024\nip ssh version 2\nline con 0\npassword Cons123\nlogin\nline vty 0 4\nlogin local\ntransport input ssh\nbanner motd #Authorized only#\n\
interface g0/0\nip address 10.1.1.1 255.255.255.252\nno shut\ninterface g0/1\nno shut\ninterface g0/1.10\nencapsulation dot1Q 10\nip address 192.168.10.1 255.255.255.0\ninterface g0/1.20\nencapsulation dot1Q 20\nip address 192.168.20.1 255.255.255.0\ninterface g0/1.99\nencapsulation dot1Q 99 native\nip address 192.168.99.1 255.255.255.0\n\
ip dhcp excluded-address 192.168.10.1 192.168.10.20\nip dhcp excluded-address 192.168.20.1 192.168.20.20\nip dhcp pool SALES\nnetwork 192.168.10.0 255.255.255.0\ndefault-router 192.168.10.1\ndns-server 8.8.8.8\nip dhcp pool HR\nnetwork 192.168.20.0 255.255.255.0\ndefault-router 192.168.20.1\ndns-server 8.8.8.8\n\
router ospf 10\nnetwork 10.1.1.0 0.0.0.3 area 0\nnetwork 192.168.10.0 0.0.0.255 area 0\nnetwork 192.168.20.0 0.0.0.255 area 0\nnetwork 192.168.99.0 0.0.0.255 area 0\npassive-interface g0/1.10\n\
access-list 10 permit 192.168.10.0 0.0.0.255\naccess-list 110 deny tcp 192.168.20.0 0.0.0.255 host 172.20.0.10 eq 80\naccess-list 110 permit ip any any\ninterface g0/1.20\nip access-group 110 in\nend");
    cfg(&mut s, r2, "en\nconf t\nhostname BR-R2\ninterface g0/0\nip address 10.1.1.2 255.255.255.252\nno shut\ninterface g0/1\nip address 172.20.0.1 255.255.255.0\nno shut\ninterface g0/2\nip address 203.0.113.2 255.255.255.0\nip nat outside\nno shut\ninterface g0/1\nip nat inside\naccess-list 1 permit 172.20.0.0 0.0.0.255\nip nat inside source list 1 interface g0/2 overload\nrouter ospf 10\nnetwork 10.1.1.0 0.0.0.3 area 0\nnetwork 172.20.0.0 0.0.0.255 area 0\nend");
    cfg(&mut s, sw, "en\nconf t\nhostname HQ-SW1\nvlan 10\nname SALES\nvlan 20\nname HR\nvlan 99\nname MGMT\ninterface fa0/2\nswitchport mode access\nswitchport access vlan 10\nswitchport port-security\nswitchport port-security maximum 2\nswitchport port-security mac-address sticky\nswitchport port-security violation restrict\nspanning-tree portfast\nspanning-tree bpduguard enable\ninterface fa0/3\nswitchport mode access\nswitchport access vlan 20\ninterface g0/1\nswitchport mode trunk\nswitchport trunk native vlan 99\nswitchport trunk allowed vlan 10,20,99\nswitchport nonegotiate\ninterface vlan 99\nip address 192.168.99.2 255.255.255.0\nno shut\nip default-gateway 192.168.99.1\nspanning-tree mode rapid-pvst\nspanning-tree vlan 10 priority 4096\nend");
    let h = &mut s.devm(pc).host; h.ip = netsim::util::parse_ip("172.20.0.10").unwrap(); h.mask = 0xffffff00; h.gw = netsim::util::parse_ip("172.20.0.1").unwrap();
    if std::env::var("LATE").is_ok() { run(&mut s, 40); }
    for id in [pa, pb] { s.devm(id).host.dhcp = true; netsim::l3::dhcp_client_start(&mut s, id); }
    run(&mut s, 60);
    cmd(&mut s, r1, "copy running-config startup-config"); cmd(&mut s, r1, "");
    for id in [r1, r2, sw] { s.consoles[id].out.clear(); }
    let shows = ["show access-lists", "show arp", "show cdp", "show cdp neighbors", "show cdp neighbors detail", "show clock", "show crypto key mypubkey rsa", "show dtp", "show errdisable recovery", "show flash", "show interfaces FastEthernet0/2", "show interfaces GigabitEthernet0/0", "show interfaces status", "show interfaces trunk", "show ip access-lists", "show ip dhcp binding", "show ip dhcp pool", "show ip interface GigabitEthernet0/0", "show ip interface brief", "show ip nat translations", "show ip ospf", "show ip ospf neighbor", "show ip protocols", "show ip route", "show ip route connected", "show ip route ospf", "show ip ssh", "show mac address-table", "show port-security", "show port-security address", "show port-security interface FastEthernet0/2", "show running-config", "show spanning-tree", "show spanning-tree summary", "show spanning-tree vlan 10", "show users", "show version", "show vlan", "show vlan brief", "show vlan id 10", "show vtp status"];
    // traffic first so tables have entries
    cmd(&mut s, pa, "ipconfig"); cmd(&mut s, pa, "ipconfig /all"); cmd(&mut s, pa, "ping 172.20.0.10"); cmd(&mut s, pa, "ping 192.168.20.21"); cmd(&mut s, pa, "tracert 172.20.0.10"); cmd(&mut s, pa, "arp -a"); cmd(&mut s, pc, "ping 1.2.3.4");
    cmd(&mut s, r1, "ping 172.20.0.10"); cmd(&mut s, r1, "traceroute 172.20.0.10");
    for d in [r1, r2, sw] { for c in shows { cmd(&mut s, d, c); } }
    // error/edge cases
    for l in ["sh ip int br x", "show ip", "s", "foo", "conf t", "interface g0/9", "ip address 1.1.1.1", "ip address 1.1.1.1 255.0.0.0 x", "router ospf", "no shutdown", "exit", "end", "disable", "enable", "show"] { cmd(&mut s, r1, l); }
}
