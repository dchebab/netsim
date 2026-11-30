use netsim::{sim::*, device::Kind, cli, compact};
fn main() {
    let mut s = Sim::new();
    let r = s.add_device(Kind::Router, "HQ-R1").unwrap();
    for l in ["", "en", "conf t", "int g0/1", "no shut", "int g0/1.10", "encapsulation dot1Q 10", "ip add 192.168.10.1 255.255.255.0", "ip domain-name hq.local", "username admin secret Cisco123", "crypto key generate rsa modulus 1024", "line vty 0 4", "login local", "transport input ssh", "end", "wr"] { cli::console_input(&mut s, r, l); }
    let n = compact::import(&compact::export(&s)).unwrap();
    let a = netsim::show::running_config(&s, r, true); let b = netsim::show::running_config(&n, r, true);
    for (x, y) in a.lines().zip(b.lines()) { if x != y { println!("ORIG: {}\nNEW:  {}", x, y); } }
    println!("{} vs {} lines", a.lines().count(), b.lines().count());
}
