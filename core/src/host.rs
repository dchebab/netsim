// PC / Laptop / Server Command Prompt (Windows-like, as on Packet Tracer hosts).
use crate::jobs::Style;
use crate::sim::*;
use crate::util::*;

pub fn host_prompt(sim: &Sim, id: usize) -> String {
    if crate::jobs::busy(sim, id) { return String::new(); }
    "C:\\>".into()
}

fn ipv6_ll(mac: &Mac) -> String {
    format!("FE80::{:X}:{:X}FF:FE{:X}:{:X}", ((mac[0] ^ 2) as u16) << 8 | mac[1] as u16, mac[2], mac[3], (mac[4] as u16) << 8 | mac[5] as u16)
}

pub fn shell_input(sim: &mut Sim, id: usize, line: &str) {
    if crate::jobs::busy(sim, id) { return; }
    let t: Vec<String> = line.split_whitespace().map(|s| s.to_string()).collect();
    if t.is_empty() { return; }
    let cmd = t[0].to_ascii_lowercase();
    let mut out = String::new();
    match cmd.as_str() {
        "ipconfig" => {
            let sub = t.get(1).map(|s| s.to_ascii_lowercase()).unwrap_or_default();
            match sub.as_str() {
                "/release" => {
                    let dm = sim.devm(id);
                    if dm.host.dhcp { dm.host.ip = 0; dm.host.mask = 0; dm.host.gw = 0; dm.host.dns = 0; }
                    out.push_str(&ipconfig(sim, id, false));
                }
                "/renew" => {
                    if !sim.dev(id).host.dhcp { out.push_str("\nCommand is valid only when the IP address is configured by DHCP.\n"); }
                    else { crate::l3::dhcp_client_start(sim, id); out.push_str("\n"); }
                }
                "/all" => out.push_str(&ipconfig(sim, id, true)),
                "" => out.push_str(&ipconfig(sim, id, false)),
                _ => out.push_str("Invalid Command.\n"),
            }
        }
        "ping" => {
            let mut count = 4; let mut size = 32; let mut forever = false; let mut dst = None;
            let mut i = 1;
            while i < t.len() {
                match t[i].as_str() {
                    "-n" => { count = t.get(i + 1).and_then(|x| x.parse().ok()).unwrap_or(4); i += 2; }
                    "-l" => { size = t.get(i + 1).and_then(|x| x.parse().ok()).unwrap_or(32); i += 2; }
                    "-t" => { forever = true; i += 1; }
                    x => { dst = parse_ip(x); i += 1; }
                }
            }
            match dst {
                Some(ip) => { sim.consoles[id].write(""); crate::jobs::start_ping(sim, id, id, ip, count, size, 1, None, Style::Win, forever); }
                None => out.push_str("Cannot ping: Invalid IP address or host name\n"),
            }
        }
        "tracert" => match t.get(1).and_then(|x| parse_ip(x)) {
            Some(ip) => { crate::jobs::start_trace(sim, id, id, ip, Style::Win); }
            None => out.push_str("Invalid Command.\n"),
        },
        "arp" => {
            let sub = t.get(1).map(|s| s.to_ascii_lowercase()).unwrap_or_default();
            if sub == "-d" { sim.devm(id).arp.clear(); }
            else if sub == "-a" {
                let dev = sim.dev(id);
                if dev.arp.is_empty() { out.push_str("No ARP Entries Found\n"); }
                else {
                    out.push_str(&format!("  Internet Address      Physical Address      Type\n"));
                    for e in &dev.arp { out.push_str(&format!("  {}{}dynamic\n", pad(&ip_str(e.ip), 22), pad(&mac_dotted(&e.mac), 22))); }
                }
            } else { out.push_str("Invalid Command.\n"); }
        }
        "ssh" => {
            // ssh -l user ip
            let user = t.iter().position(|x| x == "-l").and_then(|i| t.get(i + 1)).cloned();
            let ip = t.last().and_then(|x| parse_ip(x));
            match (user, ip) {
                (Some(u), Some(ip)) => { out.push_str("\n"); sim.consoles[id].write(&out); out.clear(); crate::jobs::start_connect(sim, id, id, "ssh", ip, Some(u)); }
                _ => out.push_str("Invalid Command.\n"),
            }
        }
        "telnet" => match t.get(1).and_then(|x| parse_ip(x)) {
            Some(ip) => { crate::jobs::start_connect(sim, id, id, "telnet", ip, None); }
            None => out.push_str("Invalid Command.\n"),
        },
        "help" | "?" => out.push_str("\nCommands available:\n\n  arp\n  ipconfig\n  ping\n  ssh\n  telnet\n  tracert\n  help\n\n"),
        "cls" => {}
        _ => out.push_str("Invalid Command.\n"),
    }
    sim.consoles[id].write(&out);
}

fn ipconfig(sim: &Sim, id: usize, all: bool) -> String {
    let dev = sim.dev(id);
    let h = &dev.host;
    let mac = dev.ports[0].mac;
    let ip = |v: u32| if v == 0 { "0.0.0.0".to_string() } else { ip_str(v) };
    let mut o = String::from("\nFastEthernet0 Connection:(default port)\n\n");
    if all {
        o.push_str(&format!("   Connection-specific DNS Suffix..: \n   Physical Address................: {}\n   Link-local IPv6 Address.........: {}\n   IPv6 Address....................: ::\n   IPv4 Address....................: {}\n   Subnet Mask.....................: {}\n   Default Gateway.................: ::\n                                     {}\n   DHCP Servers....................: 0.0.0.0\n   DHCPv6 IAID.....................: \n   DHCPv6 Client DUID..............: 00-01-00-01-{}\n   DNS Servers.....................: ::\n                                     {}\n",
            mac_dotted_upper(&mac), ipv6_ll(&mac), ip(h.ip), ip(h.mask), ip(h.gw), mac_dashed(&mac).to_uppercase(), ip(h.dns)));
    } else {
        o.push_str(&format!("   Connection-specific DNS Suffix..: \n   Link-local IPv6 Address.........: {}\n   IPv6 Address....................: ::\n   IPv4 Address....................: {}\n   Subnet Mask.....................: {}\n   Default Gateway.................: ::\n                                     {}\n",
            ipv6_ll(&mac), ip(h.ip), ip(h.mask), ip(h.gw)));
    }
    o.push_str("\nBluetooth Connection:\n\n   Connection-specific DNS Suffix..: \n   Link-local IPv6 Address.........: ::\n   IPv6 Address....................: ::\n   IPv4 Address....................: 0.0.0.0\n   Subnet Mask.....................: 0.0.0.0\n   Default Gateway.................: ::\n                                     0.0.0.0\n");
    o
}
