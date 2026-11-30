use netsim::{sim::*, device::Kind, cli};
fn main() {
    let mut s = Sim::new();
    let sw = s.add_device(Kind::Switch, "").unwrap();
    for l in ["", "en", "conf t", "int fa0/1"] { cli::console_input(&mut s, sw, l); }
    s.consoles[sw].out.clear();
    for (m, l) in [('I', "sw"), ('I', "switchport mo"), ('I', "switchport mode tr"), ('C', "int gi"), ('C', "int ra"), ('I', "spanning-tree port"), ('P', "sh run"), ('P', "copy run")] {
        println!("TAB  [{}] -> [{}]", l, cli::complete(m, l));
    }
    for (m, l) in [('I', "switchport mode "), ('C', "spanning-tree vlan 10 "), ('P', "sh"), ('P', "show ip "), ('C', "")] {
        println!("HELP [{}?]\n{}", l, cli::help(m, l));
    }
    for l in ["do sh ip int br", "spanning-tree vlan 10 priority 4097", "sw port-sec", "exit", "int g0/1", "sw mo tru", "end", "wr"] {
        println!("{}{}", cli::console_prompt(&s, sw), l);
        cli::console_input(&mut s, sw, l);
        let o = std::mem::take(&mut s.consoles[sw].out); print!("{}", o.lines().take(6).collect::<Vec<_>>().join("\n")); println!();
    }
}
