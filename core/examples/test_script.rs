// Script runner: `cargo run --release --example test_script -- file`
// Directives: add <router|switch|l3switch|pc> <name> | link <a> <pa> <b> <pb> | run <secs> | on <name> | host <name> <ip> <mask> <gw>
// Any other line is typed on the current device's console; output printed. Lines starting with # are echoed.
use netsim::{sim::*, device::Kind, cli};
fn flush(s: &mut Sim, id: usize) { let o = std::mem::take(&mut s.consoles[id].out); print!("{}", o); }
fn main() {
    let path = std::env::args().nth(1).expect("script");
    let src = std::fs::read_to_string(path).unwrap();
    let mut s = Sim::new();
    let mut names: Vec<(String, usize)> = vec![];
    let mut cur = 0usize;
    let find = |n: &Vec<(String, usize)>, x: &str| n.iter().find(|(a, _)| a == x).unwrap().1;
    for line in src.lines() {
        let w: Vec<&str> = line.split_whitespace().collect();
        if line.starts_with('#') { println!("{}", line); continue; }
        match w.first().copied() {
            Some("add") => { let k = match w[1] { "router" => Kind::Router, "switch" => Kind::Switch, "l3switch" => Kind::L3Switch, _ => Kind::Pc }; let id = s.add_device(k, w[2]).unwrap(); names.push((w[2].into(), id)); }
            Some("link") => { let a = find(&names, w[1]); let b = find(&names, w[3]); let pa = s.dev(a).find_port(w[2]).unwrap(); let pb = s.dev(b).find_port(w[4]).unwrap(); s.connect(a, pa, b, pb).unwrap(); }
            Some("run") => { let t = s.now + w[1].parse::<u64>().unwrap() * SEC; s.run_until(t); for (_, id) in names.clone() { flush(&mut s, id); } }
            Some("on") => { cur = find(&names, w[1]); flush(&mut s, cur); }
            Some("dhcp") => { let id = find(&names, w[1]); s.devm(id).host.dhcp = true; }
            Some("host") => { let id = find(&names, w[1]); let h = &mut s.devm(id).host; h.ip = netsim::util::parse_ip(w[2]).unwrap(); h.mask = netsim::util::parse_ip(w[3]).unwrap(); h.gw = netsim::util::parse_ip(w[4]).unwrap(); }
            _ => {
                let (line, wait) = match line.strip_prefix('!') { Some(l) => (l, if l.starts_with("tracert") || l.starts_with("traceroute") { 40 } else { 15 }), None => (line, 0) };
                let p = cli::console_prompt(&s, cur);
                println!("{}{}", p, line);
                cli::console_input(&mut s, cur, line);
                flush(&mut s, cur);
                if wait > 0 { for _ in 0..wait { let t = s.now + SEC; s.run_until(t); flush(&mut s, cur); } }
            }
        }
    }
}
