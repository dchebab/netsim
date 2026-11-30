// show commands and running-config generation, formatted like IOS 15 on 2911 / 2960 / 3560.
use crate::cli::Session;
use crate::device::*;
use crate::l3;
use crate::sim::*;
use crate::util::*;

// Packet Tracer 2911 / 2960 formatting quirks apply to these device kinds.
fn pt_kind(k: Kind) -> bool { matches!(k, Kind::Router | Kind::Switch) }
fn yesno(b: bool) -> &'static str { if b { "Enabled" } else { "Disabled" } }

pub fn show(sim: &mut Sim, d: usize, pat: &str, args: &[String], sess: &Session) -> String {
    let a0 = args.get(0).cloned().unwrap_or_default();
    match pat {
        "show running-config" => {
            let c = running_config(sim, d, false);
            format!("Building configuration...\n\nCurrent configuration : {} bytes\n{}", c.len() - c.matches("^C").count(), c)
        }
        "show running-config interface <IF>" => {
            let dev = sim.dev(d);
            let Some(r) = l3::find_l3_by_name(dev, &a0) else { return "% Invalid input detected at '^' marker.\n".into() };
            let body = interface_block(sim, d, r, false);
            format!("Building configuration...\n\nCurrent configuration : {} bytes\n!\n{}end\n\n", body.len() + 6, body)
        }
        "show startup-config" => match &sim.dev(d).startup {
            Some(t) => { let disp = display_config(sim, d, t); format!("Using {} bytes\n{}", disp.len(), disp) }
            None => "startup-config is not present\n".into(),
        },
        "show version" => show_version(sim, d),
        "show ip interface brief" => ip_int_brief(sim, d),
        "show ip interface" | "show ip interface <IF>" => {
            let dev = sim.dev(d);
            let mut o = String::new();
            let only = if pat.ends_with("<IF>") { match l3::find_l3_by_name(dev, &a0) { Some(r) => Some(r), None => return "% Invalid input detected at '^' marker.\n".into() } } else { None };
            for r in dev.l3_ifaces() {
                if only.map_or(false, |x| x != r) { continue; }
                let (st, pr) = if_status(sim, d, r);
                o.push_str(&format!("{} is {}, line protocol is {}{}\n", dev.if_name(r), st, pr, conn_suffix(dev, r, pr)));
                match dev.l3(r).and_then(|l| l.ip) {
                    Some((ip, m)) => o.push_str(&format!("  Internet address is {}/{}\n  Broadcast address is 255.255.255.255\n{}", ip_str(ip), mask_len(m).unwrap_or(0), if pt_kind(dev.kind) { "  Address determined by setup command\n" } else { "" })),
                    None => o.push_str("  Internet protocol processing disabled\n"),
                }
                if let Some(l) = dev.l3(r) {
                    if l.ip.is_some() {
                        o.push_str("  MTU is 1500 bytes\n");
                        if l.helpers.is_empty() { o.push_str("  Helper address is not set\n"); }
                        else if l.helpers.len() == 1 { o.push_str(&format!("  Helper address is {}\n", ip_str(l.helpers[0]))); }
                        else { o.push_str("  Helper addresses are"); for (i, h) in l.helpers.iter().enumerate() { o.push_str(&format!("{}{}\n", if i == 0 { " " } else { "                     " }, ip_str(*h))); } }
                        o.push_str("  Directed broadcast forwarding is disabled\n");
                        o.push_str(&format!("  Outgoing access list is {}\n  Inbound  access list is {}\n", l.acl_out.clone().unwrap_or_else(|| "not set".into()), l.acl_in.clone().unwrap_or_else(|| "not set".into())));
                        o.push_str(if l.extra.iter().any(|x| x == "no ip proxy-arp") { "  Proxy ARP is disabled\n" } else { "  Proxy ARP is enabled\n" });
                        if pt_kind(dev.kind) { o.push_str("  Security level is default\n  Split horizon is enabled\n  ICMP redirects are always sent\n  ICMP unreachables are always sent\n  ICMP mask replies are never sent\n  IP fast switching is disabled\n  IP fast switching on the same interface is disabled\n  IP Flow switching is disabled\n  IP Fast switching turbo vector\n  IP multicast fast switching is disabled\n  IP multicast distributed fast switching is disabled\n  Router Discovery is disabled\n  IP output packet accounting is disabled\n  IP access violation accounting is disabled\n  TCP/IP header compression is disabled\n  RTP/IP header compression is disabled\n  Probe proxy name replies are disabled\n  Policy routing is disabled\n  Network address translation is disabled\n  BGP Policy Mapping is disabled\n  Input features: MCI Check\n  WCCP Redirect outbound is disabled\n  WCCP Redirect inbound is disabled\n  WCCP Redirect exclude is disabled\n"); }
                    }
                }
            }
            o
        }
        "show interfaces" => { let dev = sim.dev(d); dev.l3_ifaces().into_iter().chain(dev.ports.iter().enumerate().filter(|(_, p)| p.switchport).map(|(i, _)| IfRef::Port(i))).collect::<Vec<_>>().into_iter().map(|r| show_interface(sim, d, r)).collect() }
        "show interfaces <IF>" => match l3::find_l3_by_name(sim.dev(d), &a0) { Some(r) => show_interface(sim, d, r), None => if pt_kind(sim.dev(d).kind) { "%Invalid interface type and number\n".into() } else { "% Invalid input detected at '^' marker.\n".into() } },
        "show interfaces status" => int_status(sim, d),
        "show interfaces trunk" => int_trunk(sim, d),
        "show interfaces <IF> switchport" => match sim.dev(d).find_port(&a0) { Some(p) => int_switchport(sim, d, p), None => "% Invalid input detected at '^' marker.\n".into() },
        "show vlan" | "show vlan brief" | "show vlan id <1-4094>" => show_vlan(sim, d, pat == "show vlan", if pat.contains("id") { a0.parse().ok() } else { None }),
        p if p.starts_with("show mac address-table") || p == "show mac-address-table" => mac_table(sim, d, p, &a0),
        "show spanning-tree" => show_stp(sim, d, None),
        "show spanning-tree vlan <1-4094>" => show_stp(sim, d, a0.parse().ok()),
        "show spanning-tree summary" => stp_summary(sim, d),
        "show ip route" => show_ip_route(sim, d, None),
        "show ip route connected" => show_ip_route(sim, d, Some("connected")),
        "show ip route static" => show_ip_route(sim, d, Some("static")),
        "show ip route ospf" => show_ip_route(sim, d, Some("ospf")),
        "show ip arp" | "show arp" => show_arp(sim, d),
        "show cdp neighbors" | "show cdp neighbors detail" | "show cdp" if !sim.dev(d).cfg.cdp_run => "% CDP is not enabled\n".into(),
        "show cdp neighbors" => cdp_neighbors(sim, d, false),
        "show cdp neighbors detail" => cdp_neighbors(sim, d, true),
        "show cdp" => "Global CDP information:\n    Sending CDP packets every 60 seconds\n    Sending a holdtime value of 180 seconds\n    Sending CDPv2 advertisements is enabled\n".into(),
        "show port-security" => psec_summary(sim, d),
        "show port-security interface <IF>" => match sim.dev(d).find_port(&a0) { Some(p) => psec_iface(sim, d, p), None => "% Invalid input detected at '^' marker.\n".into() },
        "show port-security address" => psec_addr(sim, d),
        "show ip ssh" => {
            let c = &sim.dev(d).cfg;
            if c.rsa_bits.is_none() { "SSH Disabled - version 1.99\n%Please create RSA keys (of atleast 768 bits size) to enable SSH v2.\nAuthentication timeout: 120 secs; Authentication retries: 3\n".into() }
            else { format!("SSH Enabled - version {}\nAuthentication timeout: {} secs; Authentication retries: {}\n", match c.ssh_version { Some(2) => "2.0", Some(1) => "1.5", _ => "1.99" }, c.ssh_timeout.unwrap_or(120), c.ssh_retries.unwrap_or(3)) }
        }
        "show errdisable recovery" => {
            let dev = sim.dev(d);
            if !dev.kind.is_switch() { return "% Invalid input detected at '^' marker.\n".into(); }
            let c = &dev.cfg;
            let mut o = String::from("ErrDisable Reason            Timer Status\n-----------------            --------------\n");
            for r in ["arp-inspection", "bpduguard", "channel-misconfig", "dhcp-rate-limit", "dtp-flap", "gbic-invalid", "inline-power", "l2ptguard", "link-flap", "mac-limit", "loopback", "pagp-flap", "port-mode-failure", "pppoe-ia-rate-limit", "psecure-violation", "security-violation", "sfp-config-mismatch", "storm-control", "udld", "unicast-flood", "vmps"] {
                let on = c.errdisable_causes.iter().any(|x| x == r || x == "all");
                o.push_str(&format!("{}{}\n", pad(r, 29), if on { "Enabled" } else { "Disabled" }));
            }
            let iv = c.errdisable_interval.unwrap_or(300);
            o.push_str(&format!("\nTimer interval: {} seconds\n", iv));
            let pend: Vec<&Port> = dev.ports.iter().filter(|p| p.err_disabled.as_ref().map_or(false, |r| c.errdisable_causes.iter().any(|x| x == r || x == "all"))).collect();
            if !pend.is_empty() {
                o.push_str("\nInterfaces that will be enabled at the next timeout:\n\nInterface      Errdisable reason      Time left(sec)\n---------    ---------------------    --------------\n");
                for p in pend {
                    let left = (iv as u64).saturating_sub(sim.now.saturating_sub(p.err_since) / SEC);
                    o.push_str(&format!("{}{}{}\n", pad(&short_name2(&p.name), 13), pad(p.err_disabled.as_deref().unwrap_or(""), 25), left));
                }
            }
            o
        }
        "show crypto key mypubkey rsa" => {
            let dev = sim.dev(d);
            let Some(bits) = dev.cfg.rsa_bits else { return String::new() };
            let name = match &dev.cfg.domain { Some(dn) if !dn.is_empty() => format!("{}.{}", dev.name(), dn), _ => dev.name().to_string() };
            let mut seed: u32 = 0x9e3779b9 ^ bits;
            for b in name.bytes() { seed = seed.wrapping_mul(16777619) ^ b as u32; }
            let words = ((bits as usize * 24 / 1024) / 8).max(1) * 8;
            let data = |seed: &mut u32| -> String {
                let mut o = String::new();
                for line in 0..words / 8 {
                    let ws: Vec<String> = (0..8).map(|_| { *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); format!("{:08x}", *seed) }).collect();
                    o.push_str(&format!(" {}\n", ws.join("  "))); let _ = line;
                }
                o
            };
            let mut o = format!("% Key pair was generated at: 0:0:22 UTC March 1 1993\nKey name: {}\n Storage Device: not specified\n Usage: General Purpose Key\n Key is not exportable.\n Key Data:\n", name);
            o.push_str(&data(&mut seed));
            o.push_str(&format!("% Key pair was generated at: 0:0:22 UTC March 1 1993\nKey name: {}.server\nTemporary key\n Usage: Encryption Key\n Key is not exportable.\n Key Data:\n", name));
            o.push_str(&data(&mut seed));
            o
        }
        "show ssh" => {
            let mut o = String::from("%No SSHv1 server connections running.\n");
            let n = sim.consoles.iter().filter(|c| c.remote.as_ref().map_or(false, |r| r.target == d && r.proto == "ssh")).count();
            if n == 0 { o.push_str("%No SSHv2 server connections running.\n"); }
            else { o = String::from("Connection Version Mode Encryption  Hmac\t State           Username\n"); for i in 0..n { o.push_str(&format!("{:<10} 2.0     IN   aes256-cbc  hmac-sha1    Session started  admin\n{:<10} 2.0     OUT  aes256-cbc  hmac-sha1    Session started  admin\n", i, i)); } }
            o
        }
        "show users" => {
            let mut o = String::from("    Line       User       Host(s)              Idle       Location\n");
            if !pt_kind(sim.dev(d).kind) { o.push_str(&format!("{}   0 con 0                idle                 00:00:00 \n", if sess.vty { " " } else { "*" })); }
            for (i, c) in sim.consoles.iter().filter(|c| c.remote.as_ref().map_or(false, |r| r.target == d)).enumerate() {
                let r = c.remote.as_ref().unwrap();
                o.push_str(&format!("{} {:>3} vty {}     {:<10} idle                 00:00:00 {}\n", if sess.vty { "*" } else { " " }, 2 + i, i, r.sess.user.clone().unwrap_or_default(), ip_str(r.sess.from_ip)));
            }
            o.push_str("\n  Interface    User               Mode         Idle     Peer Address\n");
            o
        }
        "show access-lists" | "show ip access-lists" => show_acls(sim, d, None),
        "show access-lists <WORD>" => show_acls(sim, d, Some(a0)),
        "show ip dhcp binding" => {
            let mut o = String::from("IP address       Client-ID/              Lease expiration        Type\n                 Hardware address\n");
            for b in &sim.dev(d).dhcp_bindings { o.push_str(&format!("{:<17}{:<25}--                     Automatic\n", ip_str(b.ip), mac_dotted_upper(&b.mac))); }
            o
        }
        "show ip dhcp pool" => {
            let dev = sim.dev(d);
            let mut o = String::new();
            for p in &dev.cfg.dhcp_pools {
                let leased = dev.dhcp_bindings.iter().filter(|b| b.pool == p.name).count();
                let total = p.network.map(|(_, m)| (!m).saturating_sub(1)).unwrap_or(0);
                let excl: u32 = dev.cfg.dhcp_excluded.len() as u32;
                o.push_str(&format!("\nPool {} :\n Utilization mark (high/low)    : 100 / 0\n Subnet size (first/next)       : 0 / 0 \n Total addresses                : {}\n Leased addresses               : {}\n Excluded addresses             : {}\n Pending event                  : none\n", p.name, total, leased, excl));
                if let Some((n, m)) = p.network {
                    o.push_str(&format!("\n 1 subnet is currently in the pool\n Current index        IP address range                    Leased/Excluded/Total\n {:<21}{:<17}- {:<18}{:<5}/ {:<6}/ {}\n", ip_str(n + 1), ip_str(n + 1), ip_str((n | !m) - 1), leased, excl, total));
                }
            }
            o
        }
        "show ip nat translations" => {
            let dev = sim.dev(d);
            if pt_kind(dev.kind) && dev.cfg.nat_static.is_empty() && dev.nat_table.is_empty() { return String::new(); }
            let mut o = String::from("Pro  Inside global     Inside local       Outside local      Outside global\n");
            for s in &dev.cfg.nat_static { o.push_str(&format!("---  {:<17}{:<19}---                ---\n", ip_str(s.global), ip_str(s.local))); }
            for e in &dev.nat_table { o.push_str(&format!("icmp {:<17}{:<19}---                ---\n", format!("{}:{}", ip_str(e.2), e.3), format!("{}:{}", ip_str(e.0), e.1))); }
            o
        }
        "show ip ospf neighbor" => {
            let mut o = String::from("\n\nNeighbor ID     Pri   State           Dead Time   Address         Interface\n");
            let dev = sim.dev(d);
            for a in sim.ospf_adj.iter().filter(|a| a.dev == d) {
                // elect DR/BDR on this segment: highest priority, then router id (priority 0 never)
                let mut cands: Vec<(u32, u32, bool)> = vec![(crate::ospf::ospf_priority(dev, a.iface), dev.cfg.ospf.first().map_or(0, |o| crate::ospf::router_id(dev, o)), true)];
                for b in sim.ospf_adj.iter().filter(|b| b.dev == d && b.iface == a.iface) { cands.push((crate::ospf::ospf_priority(sim.dev(b.nbr), b.nbr_iface), b.nbr_rid, false)); }
                cands.retain(|c| c.0 > 0);
                cands.sort_by(|x, y| (y.0, y.1).cmp(&(x.0, x.1)));
                let npri = crate::ospf::ospf_priority(sim.dev(a.nbr), a.nbr_iface);
                let role = |rid: u32, me: bool| -> &'static str { match cands.iter().position(|c| c.1 == rid && c.2 == me) { Some(0) => "DR", Some(1) => "BDR", _ => "DROTHER" } };
                let myrole = role(dev.cfg.ospf.first().map_or(0, |o| crate::ospf::router_id(dev, o)), true);
                let nrole = role(a.nbr_rid, false);
                let st = if crate::ospf::ospf_p2p(dev, a.iface) && crate::ospf::ospf_p2p(sim.dev(a.nbr), a.nbr_iface) { "FULL/  -".to_string() }
                    else if myrole == "DROTHER" && nrole == "DROTHER" { "2WAY/DROTHER".to_string() } else { format!("FULL/{}", nrole) };
                o.push_str(&format!("{:<16}{:>3}   {:<16}00:00:3{}    {:<16}{}\n", ip_str(a.nbr_rid), npri, st, 5, ip_str(a.nbr_ip), dev.if_name(a.iface)));
            }
            o
        }
        "show ip ospf" => {
            let dev = sim.dev(d);
            if pt_kind(dev.kind) {
                let mut out = String::new();
                for o in &dev.cfg.ospf {
                    let mut areas: Vec<u32> = o.networks.iter().map(|n| n.area).collect();
                    areas.sort(); areas.dedup();
                    out.push_str(&format!(" Routing Process \"ospf {}\" with ID {}\n Supports only single TOS(TOS0) routes\n Supports opaque LSA\n SPF schedule delay 5 secs, Hold time between two SPFs 10 secs\n Minimum LSA interval 5 secs. Minimum LSA arrival 1 secs\n Number of external LSA 0. Checksum Sum 0x000000\n Number of opaque AS LSA 0. Checksum Sum 0x000000\n Number of DCbitless external and opaque AS LSA 0\n Number of DoNotAge external and opaque AS LSA 0\n Number of areas in this router is {}. {} normal 0 stub 0 nssa\n External flood list length 0\n", o.pid, ip_str(crate::ospf::router_id(dev, o)), areas.len(), areas.len()));
                    for a in areas {
                        let nif = dev.all_ips().iter().filter(|(r, ip, _)| dev.l3_up(*r) && crate::ospf::ospf_area(o, *ip) == Some(a)).count();
                        let adjs: Vec<&crate::ospf::Adj> = sim.ospf_adj.iter().filter(|x| x.dev == d && x.area == a).collect();
                        let mut rids: Vec<u32> = adjs.iter().map(|x| x.nbr_rid).collect(); rids.sort(); rids.dedup();
                        let mut segs: Vec<IfRef> = adjs.iter().filter(|x| !(crate::ospf::ospf_p2p(dev, x.iface) && crate::ospf::ospf_p2p(sim.dev(x.nbr), x.nbr_iface))).map(|x| x.iface).collect(); segs.dedup();
                        out.push_str(&format!("    Area {}\n        Number of interfaces in this area is {}\n        Area has no authentication\n        SPF algorithm executed 2 times\n        Area ranges are\n        Number of LSA {}. Checksum Sum 0x010f6e\n        Number of opaque link LSA 0. Checksum Sum 0x000000\n        Number of DCbitless LSA 0\n        Number of indication LSA 0\n        Number of DoNotAge LSA 0\n        Flood list length 0\n", if a == 0 { "BACKBONE(0)".to_string() } else { a.to_string() }, nif, 1 + rids.len() + segs.len()));
                    }
                }
                return out;
            }
            dev.cfg.ospf.iter().map(|o| format!(" Routing Process \"ospf {}\" with ID {}\n Supports only single TOS(TOS0) routes\n SPF schedule delay 5 secs, Hold time between two SPFs 10 secs\n Number of areas in this router is 1. 1 normal 0 stub 0 nssa\n", o.pid, ip_str(crate::ospf::router_id(dev, o)))).collect()
        }
        "show ip protocols" => {
            let dev = sim.dev(d);
            let mut o = String::new();
            for op in &dev.cfg.ospf {
                o.push_str(&format!("\nRouting Protocol is \"ospf {}\"\n  Outgoing update filter list for all interfaces is not set \n  Incoming update filter list for all interfaces is not set \n  Router ID {}\n  Number of areas in this router is 1. 1 normal 0 stub 0 nssa\n  Maximum path: 4\n  Routing for Networks:\n", op.pid, ip_str(crate::ospf::router_id(dev, op))));
                for n in &op.networks { o.push_str(&format!("    {} {} area {}\n", ip_str(n.net), ip_str(n.wildcard), n.area)); }
                if !op.passive.is_empty() { o.push_str("  Passive Interface(s): \n"); for p in &op.passive { o.push_str(&format!("    {}\n", p)); } }
                o.push_str("  Routing Information Sources:  \n    Gateway         Distance      Last Update \n");
                let mut gws: Vec<u32> = sim.ospf_adj.iter().filter(|a| a.dev == d).map(|a| a.nbr_rid).collect();
                gws.push(crate::ospf::router_id(dev, op)); gws.sort(); gws.dedup();
                let t = sim.now / SEC;
                for g in gws { o.push_str(&format!("    {}110      {:02}:{:02}:{:02}\n", pad(&ip_str(g), 21), t / 3600, (t / 60) % 60, t % 60)); }
                o.push_str("  Distance: (default is 110)\n");
            }
            o
        }
        "show clock" => {
            let s = sim.now / SEC;
            format!("*{}:{:02}:{:02}.{:03} UTC Mon Mar 1 1993\n", s / 3600, (s / 60) % 60, s % 60, (sim.now / 1000) % 1000)
        }
        "show history" => String::new(),
        "show vtp status" if pt_kind(sim.dev(d).kind) => {
            let dev = sim.dev(d);
            let c = &dev.cfg;
            let upd = dev.svis.iter().filter(|s| s.l3.ip.is_some()).min_by_key(|s| s.vlan).map(|s| format!("Local updater ID is {} on interface Vl{} (lowest numbered VLAN interface found)", ip_str(s.l3.ip.unwrap().0), s.vlan)).unwrap_or_else(|| "Local updater ID is 0.0.0.0 (no valid interface found)".into());
            format!("VTP Version                     : 1\nConfiguration Revision          : 0\nMaximum VLANs supported locally : {}\nNumber of existing VLANs        : {}\nVTP Operating Mode              : {}\nVTP Domain Name                 : {}\nVTP Pruning Mode                : Disabled\nVTP V2 Mode                     : Disabled\nVTP Traps Generation            : Disabled\nMD5 digest                      : 0x7D 0x5A 0xA6 0x0E 0x9A 0x72 0xA0 0x3A \nConfiguration last modified by 0.0.0.0 at 0-0-00 00:00:00\n{}\n",
                if dev.kind == Kind::Router { 36 } else { 255 }, if c.vlans.is_empty() { 5 } else { c.vlans.len() }, capitalize(&c.vtp_mode), c.vtp_domain.clone().unwrap_or_default(), upd)
        }
        "show vtp status" => {
            let c = &sim.dev(d).cfg;
            format!("VTP Version capable             : 1 to 2\nVTP version running             : 1\nVTP Domain Name                 : {}\nVTP Pruning Mode                : Disabled\nVTP Traps Generation            : Disabled\nDevice ID                       : {}\nConfiguration last modified by 0.0.0.0 at 0-0-00 00:00:00\nLocal updater ID is 0.0.0.0 (no valid interface found)\n\nFeature VLAN :\n--------------\nVTP Operating Mode                : {}\nMaximum VLANs supported locally   : 255\nNumber of existing VLANs          : {}\nConfiguration Revision            : 0\n",
                c.vtp_domain.clone().unwrap_or_default(), mac_dotted(&sim.dev(d).base_mac), capitalize(&c.vtp_mode), c.vlans.len())
        }
        "show flash:" | "show flash" if sim.dev(d).kind == Kind::Switch => "Directory of flash:/\n\n    1  -rw-     4414921           <no date>  c2960-lanbase-mz.122-25.FX.bin\n    2  -rw-         736           <no date>  vlan.dat\n\n64016384 bytes total (59600727 bytes free)\n".into(),
        "show flash:" | "show flash" if sim.dev(d).kind == Kind::Router => "\nSystem flash directory:\nFile  Length   Name/status\n  3   33591768 c2900-universalk9-mz.SPA.151-4.M4.bin\n  2   28282    sigdef-category.xml\n  1   227537   sigdef-default.xml\n[33847587 bytes used, 221896413 available, 255744000 total]\n249856K bytes of processor board System flash (Read/Write)\n\n".into(),
        "show flash:" | "show flash" => {
            let (img, size) = match sim.dev(d).kind { Kind::Router => ("c2900-universalk9-mz.SPA.151-4.M4.bin", 33591768), Kind::Switch => ("c2960-lanbasek9-mz.150-2.SE4.bin", 4670455), _ => ("c3560-advipservicesk9-mz.122-37.SE1.bin", 8662192) };
            format!("\nSystem flash directory:\nFile  Length   Name/status\n  3   {:<8} {}\n[{} bytes used, {} available, 64016384 total]\n63488K bytes of processor board System flash (Read/Write)\n\n", size, img, size, 64016384 - size)
        }
        "show dtp" if sim.dev(d).kind == Kind::Switch => {
            let n = sim.dev(d).ports.iter().filter(|p| p.switchport && p.link_up && !p.nonegotiate && matches!(p.mode, SwMode::DynAuto | SwMode::DynDesirable)).count();
            format!("Global DTP information\n    Sending DTP Hello packets every 30 seconds\n    Dynamic Trunk timeout is 300 seconds\n    {} interfaces using DTP\n", n)
        }
        "show dtp" => "Global DTP information\n\tSending DTP Hello packets every 30 seconds\n\tDynamic Trunk timeout is 300 seconds\n".into(),
        _ => "% Command not supported in this simulator yet\n".into(),
    }
}

fn pname(dev: &Device, n: &str) -> String { if dev.kind == Kind::Switch { short_name(n) } else { short_name2(n) } }
fn conn_suffix(dev: &Device, r: IfRef, pr: &str) -> &'static str {
    if pt_kind(dev.kind) && pr == "up" && matches!(r, IfRef::Port(_)) { " (connected)" } else { "" }
}
fn capitalize(s: &str) -> String { let mut c = s.chars(); match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() } }

pub fn if_status(sim: &Sim, d: usize, r: IfRef) -> (&'static str, &'static str) {
    let dev = sim.dev(d);
    match r {
        IfRef::Port(p) => {
            let port = &dev.ports[p];
            if port.err_disabled.is_some() { return ("down", "down (err-disabled)"); }
            if port.shutdown { return ("administratively down", "down"); }
            if port.link_up { ("up", "up") } else { ("down", "down") }
        }
        IfRef::Sub(i) => {
            let s = &dev.subifs[i];
            if s.l3.shutdown || dev.ports[s.parent].shutdown { return ("administratively down", "down"); }
            if dev.ports[s.parent].link_up { ("up", "up") } else { ("down", "down") }
        }
        IfRef::Svi(v) => {
            let s = dev.svis.iter().find(|s| s.vlan == v).unwrap();
            if s.l3.shutdown { return ("administratively down", "down"); }
            if s.line_up { ("up", "up") } else { ("up", "down") }
        }
        IfRef::Loop(n) => { let l = dev.loopbacks.iter().find(|l| l.num == n).unwrap(); if l.l3.shutdown { ("administratively down", "down") } else { ("up", "up") } }
    }
}

fn ip_int_brief(sim: &Sim, d: usize) -> String {
    let dev = sim.dev(d);
    let mut o = String::from("Interface              IP-Address      OK? Method Status                Protocol \n");
    let mut refs: Vec<IfRef> = (0..dev.ports.len()).map(IfRef::Port).collect();
    // sub-interfaces right after their parent
    let mut ordered = vec![];
    for r in refs.drain(..) {
        ordered.push(r);
        if let IfRef::Port(p) = r { for (i, s) in dev.subifs.iter().enumerate() { if s.parent == p { ordered.push(IfRef::Sub(i)); } } }
    }
    for l in &dev.loopbacks { ordered.push(IfRef::Loop(l.num)); }
    for s in &dev.svis { ordered.push(IfRef::Svi(s.vlan)); }
    for r in ordered {
        let (st, pr) = if_status(sim, d, r);
        let l3 = match r { IfRef::Port(p) if dev.ports[p].switchport => None, _ => dev.l3(r) };
        let (ip, method) = match l3.and_then(|l| l.ip) {
            Some((ip, _)) => (ip_str(ip), "manual"),
            None => ("unassigned".to_string(), if l3.map_or(false, |l| l.dhcp) { "DHCP" } else if dev.kind == Kind::Switch { "manual" } else { "unset" }),
        };
        let pr = if pr.starts_with("down (") { "down" } else { pr };
        o.push_str(&format!("{}{}YES {}{}{}\n", pad(&dev.if_name(r), 23), pad(&ip, 16), pad(method, 7), pad(st, 22), pad(pr, 9)));
    }
    if dev.kind == Kind::Router { o.push_str(&format!("{}{}YES {}{}{}\n", pad("Vlan1", 23), pad("unassigned", 16), pad("unset", 7), pad("administratively down", 22), pad("down", 9))); }
    o
}

fn show_version(sim: &Sim, d: usize) -> String {
    let dev = sim.dev(d);
    let up = (sim.now - dev.booted_at) / SEC;
    let uptime = format!("{} minutes, {} seconds", up / 60, up % 60);
    match dev.kind {
        Kind::Router => format!("Cisco IOS Software, C2900 Software (C2900-UNIVERSALK9-M), Version 15.1(4)M4, RELEASE SOFTWARE (fc2)\nTechnical Support: http://www.cisco.com/techsupport\nCopyright (c) 1986-2012 by Cisco Systems, Inc.\nCompiled Thurs 5-Jan-12 15:41 by pt_team\n\nROM: System Bootstrap, Version 15.1(4)M4, RELEASE SOFTWARE (fc1)\ncisco2911 uptime is {}\nSystem returned to ROM by power-on\nSystem image file is \"flash0:c2900-universalk9-mz.SPA.151-1.M4.bin\"\nLast reload type: Normal Reload\n\nThis product contains cryptographic features and is subject to United\nStates and local country laws governing import, export, transfer and\nuse. Delivery of Cisco cryptographic products does not imply\nthird-party authority to import, export, distribute or use encryption.\nImporters, exporters, distributors and users are responsible for\ncompliance with U.S. and local country laws. By using this product you\nagree to comply with applicable laws and regulations. If you are unable\nto comply with U.S. and local laws, return this product immediately.\n\nA summary of U.S. laws governing Cisco cryptographic products may be found at:\nhttp://www.cisco.com/wwl/export/crypto/tool/stqrg.html\n\nIf you require further assistance please contact us by sending email to\nexport@cisco.com.\nCisco CISCO2911/K9 (revision 1.0) with 491520K/32768K bytes of memory.\nProcessor board ID FTX1524{sn}\n3 Gigabit Ethernet interfaces\nDRAM configuration is 64 bits wide with parity disabled.\n255K bytes of non-volatile configuration memory.\n249856K bytes of ATA System CompactFlash 0 (Read/Write)\n\nLicense Info:\n\nLicense UDI:\n\n-------------------------------------------------\nDevice#   PID                   SN\n-------------------------------------------------\n*0        CISCO2911/K9          FTX1524{sn}-\n\n\nTechnology Package License Information for Module:'c2900'\n\n----------------------------------------------------------------\nTechnology    Technology-package          Technology-package\n              Current       Type          Next reboot\n-----------------------------------------------------------------\nipbase        ipbasek9      Permanent     ipbasek9\nsecurity      None          None          None\nuc            None          None          None\ndata          None          None          None\n\nConfiguration register is 0x2102\n", uptime, sn = &mac_dotted_upper(&dev.base_mac).replace('.', "")[8..]),
        Kind::Switch => format!("Cisco IOS Software, C2960 Software (C2960-LANBASE-M), Version 12.2(25)FX, RELEASE SOFTWARE (fc1)\nCopyright (c) 1986-2005 by Cisco Systems, Inc.\nCompiled Wed 12-Oct-05 22:05 by pt_team\n\nROM: C2960 Boot Loader (C2960-HBOOT-M) Version 12.2(25r)FX, RELEASE SOFTWARE (fc4)\n\nSystem returned to ROM by power-on\n\nCisco WS-C2960-24TT (RC32300) processor (revision C0) with 21039K bytes of memory.\n\n\n24 FastEthernet/IEEE 802.3 interface(s)\n2 Gigabit Ethernet/IEEE 802.3 interface(s)\n\n63488K bytes of flash-simulated non-volatile configuration memory.\nBase ethernet MAC Address       : {}\nMotherboard assembly number     : 73-9832-06\nPower supply part number        : 341-0097-02\nMotherboard serial number       : FOC103248MJ\nPower supply serial number      : DCA102133JA\nModel revision number           : B0\nMotherboard revision number     : C0\nModel number                    : WS-C2960-24TT\nSystem serial number            : FOC1033Z1EY\nTop Assembly Part Number        : 800-26671-02\nTop Assembly Revision Number    : B0\nVersion ID                      : V02\nCLEI Code Number                : COM3K00BRA\nHardware Board Revision Number  : 0x01\n\n\nSwitch   Ports  Model              SW Version              SW Image\n------   -----  -----              ----------              ----------\n*    1   26     WS-C2960-24TT      12.2                    C2960-LANBASE-M\n\nConfiguration register is 0xF\n", mac_dotted_upper(&dev.base_mac)),
        _ => {
            let sw = dev.kind == Kind::Switch;
            format!("Cisco IOS Software, {} Software ({}), Version {}, RELEASE SOFTWARE (fc1)\nTechnical Support: http://www.cisco.com/techsupport\nCopyright (c) 1986-2013 by Cisco Systems, Inc.\n\nROM: Bootstrap program is {} boot loader\n\n{} uptime is {}\nSystem returned to ROM by power-on\nSystem image file is \"flash:{}\"\n\n{} processor (revision B0) with 65536K bytes of memory.\n24 FastEthernet/IEEE 802.3 interface(s)\n2 Gigabit Ethernet/IEEE 802.3 interface(s)\n\n64K bytes of flash-simulated non-volatile configuration memory.\nBase ethernet MAC Address       : {}\nModel number                    : {}\n\nConfiguration register is 0xF\n",
                if sw { "C2960" } else { "C3560" }, if sw { "C2960-LANBASEK9-M" } else { "C3560-ADVIPSERVICESK9-M" }, if sw { "15.0(2)SE4" } else { "12.2(37)SE1" },
                if sw { "C2960" } else { "C3560" }, dev.name(), uptime, if sw { "c2960-lanbasek9-mz.150-2.SE4.bin" } else { "c3560-advipservicesk9-mz.122-37.SE1.bin" },
                if sw { "cisco WS-C2960-24TT-L (PowerPC405)" } else { "cisco WS-C3560-24PS (PowerPC405)" }, mac_dotted_upper(&dev.base_mac).replace('.', "").chars().collect::<Vec<_>>().chunks(2).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join(":"),
                if sw { "WS-C2960-24TT-L" } else { "WS-C3560-24PS" })
        }
    }
}

fn show_interface(sim: &Sim, d: usize, r: IfRef) -> String {
    let dev = sim.dev(d);
    let (st, pr) = if_status(sim, d, r);
    let name = dev.if_name(r);
    let mac = mac_dotted(&dev.if_mac(r));
    let (hw, bw) = match r {
        IfRef::Port(p) => (if dev.ports[p].gig { "Gigabit Ethernet" } else { "Fast Ethernet" }, if dev.ports[p].gig { 1000000 } else { 100000 }),
        IfRef::Sub(i) => (if dev.ports[dev.subifs[i].parent].gig { "Gigabit Ethernet" } else { "Fast Ethernet" }, if dev.ports[dev.subifs[i].parent].gig { 1000000 } else { 100000 }),
        IfRef::Svi(_) => ("EtherSVI", 100000), IfRef::Loop(_) => ("Loopback", 8000000),
    };
    let rtr = dev.kind == Kind::Router;
    let swk = dev.kind == Kind::Switch;
    let hw = if rtr && matches!(r, IfRef::Port(_) | IfRef::Sub(_)) { "CN Gigabit Ethernet" } else if swk && matches!(r, IfRef::Port(_)) { "Lance" } else { hw };
    let mut o = format!("{} is {}, line protocol is {}{}\n  Hardware is {}, address is {} (bia {})\n", name, st, pr, conn_suffix(dev, r, pr), hw, mac, mac);
    if let Some(l) = dev.l3(r) {
        if let IfRef::Port(p) = r { if !dev.ports[p].desc.is_empty() { o.push_str(&format!("  Description: {}\n", dev.ports[p].desc)); } } else if !l.desc.is_empty() { o.push_str(&format!("  Description: {}\n", l.desc)); }
        if let (Some((ip, m)), false) = (l.ip, matches!(r, IfRef::Port(p) if dev.ports[p].switchport)) { o.push_str(&format!("  Internet address is {}/{}\n", ip_str(ip), mask_len(m).unwrap_or(0))); }
    }
    let (mtu, dly) = if swk && matches!(r, IfRef::Port(_)) { ("", 100) } else if rtr && matches!(r, IfRef::Port(_) | IfRef::Sub(_)) { ("  MTU 1500 bytes,", 10) } else { ("  MTU 1500 bytes,", 100) };
    o.push_str(&format!("{} BW {} Kbit, DLY {} usec,\n     reliability 255/255, txload 1/255, rxload 1/255\n", mtu, bw, dly));
    if let IfRef::Sub(i) = r { if let Some(v) = dev.subifs[i].encap { o.push_str(&format!("  Encapsulation 802.1Q Virtual LAN, Vlan ID  {}\n", v)); } }
    else { o.push_str("  Encapsulation ARPA, loopback not set\n  Keepalive set (10 sec)\n"); }
    if let IfRef::Port(p) = r {
        let port = &dev.ports[p];
        if rtr {
            let dup = if port.duplex == "half" { "Half Duplex" } else { "Full Duplex" };
            let sp = if port.speed == "auto" { "100".to_string() } else { port.speed.clone() };
            o.push_str(&format!("  {}, {}Mbps, link type is auto, media type is RJ45\n  output flow-control is unsupported, input flow-control is unsupported\n  ARP type: ARPA, ARP Timeout 04:00:00, \n", dup, sp));
        } else {
            let dup = if port.duplex == "auto" { "Full-duplex".to_string() } else { format!("{}-duplex", capitalize(&port.duplex)) };
            let sp = if port.speed == "auto" { if port.gig && !swk { "1000Mb/s" } else { "100Mb/s" }.to_string() } else { format!("{}Mb/s", port.speed) };
            o.push_str(&format!("  {}, {}{}\n", dup, sp, if swk { "" } else { ", media type is RJ45" }));
            o.push_str(&format!("  input flow-control is off, output flow-control is off\n  ARP type: ARPA, ARP Timeout {}\n", if swk { "00:04:00" } else { "04:00:00" }));
        }
        o.push_str(&format!("  Last input 00:00:08, output 00:00:05, output hang never\n  Last clearing of \"show interface\" counters never\n  Input queue: {}; Total output drops: 0\n  Queueing strategy: fifo\n  Output queue :0/40 (size/max)\n  5 minute input rate 0 bits/sec, 0 packets/sec\n  5 minute output rate 0 bits/sec, 0 packets/sec\n", if swk { "0/75/0/0 (size/max/drops/flushes)" } else { "0/75/0 (size/max/drops)" }));
        o.push_str(&format!("     {} packets input, {} bytes, 0 no buffer\n     Received 0 broadcasts, 0 runts, 0 giants, 0 throttles\n     0 input errors, 0 CRC, 0 frame, 0 overrun, 0 ignored, 0 abort\n     0 watchdog, {} multicast, 0 pause input\n     0 input packets with dribble condition detected\n     {} packets output, {} bytes, 0 underruns\n     0 output errors, 0 collisions, 1 interface resets\n{}     0 babbles, 0 late collision, 0 deferred\n     0 lost carrier, 0 no carrier\n     0 output buffer failures, 0 output buffers swapped out\n", port.rx_pkts, port.rx_pkts * 64, if rtr { 1017 } else { 0 }, port.tx_pkts, port.tx_pkts * 64, if swk { "" } else { "     0 unknown protocol drops\n" }));
    }
    o
}

fn port_status_word(sim: &Sim, d: usize, p: usize) -> &'static str {
    let port = &sim.dev(d).ports[p];
    if port.err_disabled.is_some() { "err-disabled" } else if port.shutdown { "disabled" } else if port.link_up { "connected" } else { "notconnect" }
}
fn int_status(sim: &Sim, d: usize) -> String {
    let dev = sim.dev(d);
    let mut o = String::from("Port      Name               Status       Vlan       Duplex  Speed Type\n");
    for (i, p) in dev.ports.iter().enumerate() {
        let vlan = if !p.switchport { "routed".to_string() } else if p.oper_trunk { "trunk".into() } else { p.access_vlan.to_string() };
        let ty = if p.gig { "10/100/1000BaseTX" } else { "10/100BaseTX" };
        let (dup, sp) = if p.link_up { (if p.duplex == "auto" { "a-full".to_string() } else { p.duplex.clone() }, if p.speed == "auto" { if p.gig && dev.kind != Kind::Switch { "a-1000".to_string() } else { "a-100".into() } } else { p.speed.clone() }) } else { (p.duplex.clone(), p.speed.clone()) };
        o.push_str(&format!("{}{}{}{}{}{}{}\n", pad(&pname(dev, &p.name), 10), pad(&p.desc.chars().take(18).collect::<String>(), 19), pad(port_status_word(sim, d, i), 13), pad(&vlan, 11), pad(&dup, 8), pad(&sp, if sp.len() >= 6 { 7 } else { 6 }), ty));
    }
    o
}
fn int_trunk(sim: &Sim, d: usize) -> String {
    let dev = sim.dev(d);
    let trunks: Vec<usize> = (0..dev.ports.len()).filter(|&p| dev.ports[p].switchport && dev.ports[p].oper_trunk && dev.ports[p].link_up).collect();
    if trunks.is_empty() { return String::new(); }
    let mut o = String::from("Port        Mode         Encapsulation  Status        Native vlan\n");
    for &p in &trunks {
        let port = &dev.ports[p];
        let mode = match port.mode { SwMode::Trunk => "on", SwMode::DynDesirable => "desirable", SwMode::DynAuto => "auto", SwMode::Access => "off" };
        let enc = if dev.kind == Kind::L3Switch && port.encap == Encap::Auto { "n-802.1q" } else { "802.1q" };
        o.push_str(&format!("{}{}{}{}{}\n", pad(&pname(dev, &port.name), 12), pad(mode, 13), pad(enc, 15), pad("trunking", 14), port.native));
    }
    o.push_str("\nPort        Vlans allowed on trunk\n");
    for &p in &trunks { let port = &dev.ports[p]; o.push_str(&format!("{}{}\n", pad(&pname(dev, &port.name), 12), if port.allowed.is_all() { "1-4094".into() } else { let r = port.allowed.to_ranges(); if r.is_empty() { "none".into() } else { r } })); }
    o.push_str("\nPort        Vlans allowed and active in management domain\n");
    for &p in &trunks {
        let v = sim.port_vlans(d, p);
        o.push_str(&format!("{}{}\n", pad(&pname(dev, &dev.ports[p].name), 12), if v.is_empty() { "none".into() } else { ranges_str(&v) }));
    }
    o.push_str("\nPort        Vlans in spanning tree forwarding state and not pruned\n");
    for &p in &trunks {
        let v: Vec<u16> = sim.port_vlans(d, p).into_iter().filter(|v| sim.stp_state(d, p, *v) == StpState::Forwarding).collect();
        o.push_str(&format!("{}{}\n", pad(&pname(dev, &dev.ports[p].name), 12), if v.is_empty() { "none".into() } else { ranges_str(&v) }));
    }
    o
}
fn int_switchport(sim: &Sim, d: usize, p: usize) -> String {
    let dev = sim.dev(d);
    let port = &dev.ports[p];
    if !port.switchport { return format!("Name: {}\nSwitchport: Disabled\n", short_name2(&port.name)); }
    let admin = match port.mode { SwMode::Access => "static access", SwMode::Trunk => "trunk", SwMode::DynAuto => "dynamic auto", SwMode::DynDesirable => "dynamic desirable" };
    let oper = if !port.link_up { "down" } else if port.oper_trunk { "trunk" } else { "static access" };
    format!("Name: {}\nSwitchport: Enabled\nAdministrative Mode: {}\nOperational Mode: {}\nAdministrative Trunking Encapsulation: dot1q\nOperational Trunking Encapsulation: {}\nNegotiation of Trunking: {}\nAccess Mode VLAN: {} ({})\nTrunking Native Mode VLAN: {} ({})\nVoice VLAN: {}\nAdministrative private-vlan host-association: none\nAdministrative private-vlan mapping: none\nOperational private-vlan: none\nTrunking VLANs Enabled: {}\nPruning VLANs Enabled: 2-1001\nCapture Mode Disabled\nCapture VLANs Allowed: ALL\nProtected: false\nUnknown unicast blocked: disabled\nUnknown multicast blocked: disabled\nAppliance trust: none\n",
        short_name2(&port.name), admin, oper, if port.oper_trunk { "dot1q" } else { "native" }, if port.nonegotiate { "Off" } else { "On" },
        port.access_vlan, dev.cfg.vlans.get(&port.access_vlan).cloned().unwrap_or_else(|| "Inactive".into()), port.native, dev.cfg.vlans.get(&port.native).cloned().unwrap_or_else(|| "Inactive".into()),
        port.voice_vlan.map(|v| v.to_string()).unwrap_or_else(|| "none".into()), if port.allowed.is_all() { "ALL".into() } else { port.allowed.to_ranges() })
}

fn show_vlan(sim: &Sim, d: usize, full: bool, only: Option<u16>) -> String {
    let dev = sim.dev(d);
    let pt = pt_kind(dev.kind);
    if !dev.kind.is_switch() && !(pt && dev.kind == Kind::Router) { return "% Invalid input detected at '^' marker.\n".into(); }
    let vlans: std::collections::BTreeMap<u16, String> = if dev.cfg.vlans.is_empty() {
        [(1, "default"), (1002, "fddi-default"), (1003, "token-ring-default"), (1004, "fddinet-default"), (1005, "trnet-default")].iter().map(|(v, n)| (*v, n.to_string())).collect()
    } else { dev.cfg.vlans.clone() };
    if let Some(x) = only { if !vlans.contains_key(&x) { return format!("VLAN id {} not found in current VLAN database\n", x); } }
    let mut o = String::from("\nVLAN Name                             Status    Ports\n---- -------------------------------- --------- -------------------------------\n");
    for (v, name) in &vlans {
        if let Some(x) = only { if *v != x { continue; } }
        let ports: Vec<String> = dev.ports.iter().filter(|p| p.switchport && !p.oper_trunk && (p.access_vlan == *v || p.voice_vlan == Some(*v))).map(|p| pname(dev, &p.name)).collect();
        let status = if (1002..=1005).contains(v) { "active" } else if dev.cfg.vlan_shut.contains(v) { "act/lshut" } else { "active" };
        let mut lines: Vec<String> = vec![];
        let mut cur = String::new();
        let sep = if pt { "" } else { "," };
        for p in ports {
            let add = if cur.is_empty() { p.clone() } else { format!(", {}", p) };
            if cur.len() + add.len() > 31 { lines.push(format!("{}{}", cur, sep)); cur = p; } else { cur.push_str(&add); }
        }
        lines.push(cur);
        o.push_str(&format!("{}{}{}{}\n", pad(&v.to_string(), 5), pad(name, 33), pad(status, 10), lines[0]));
        for l in &lines[1..] { o.push_str(&format!("{}{}\n", " ".repeat(48), l)); }
    }
    if full || only.is_some() {
        o.push_str("\nVLAN Type  SAID       MTU   Parent RingNo BridgeNo Stp  BrdgMode Trans1 Trans2\n---- ----- ---------- ----- ------ ------ -------- ---- -------- ------ ------\n");
        for v in vlans.keys() {
            if let Some(x) = only { if *v != x { continue; } }
            let ty = match v { 1002 => "fddi ", 1003 => "tr   ", 1004 => "fdnet", 1005 => "trnet", _ => "enet " };
            let stp = if pt { match v { 1004 => "ieee", 1005 => "ibm ", _ => "-   " } } else { "-   " };
            o.push_str(&format!("{}{} {}     1500  -      -      -        {} -        0      0\n", pad(&v.to_string(), 5), ty, 100000 + *v as u32, stp));
        }
    }
    if full && pt {
        o.push_str("\nVLAN Type  SAID       MTU   Parent RingNo BridgeNo Stp  BrdgMode Trans1 Trans2\n---- ----- ---------- ----- ------ ------ -------- ---- -------- ------ ------\n\nRemote SPAN VLANs\n------------------------------------------------------------------------------\n\nPrimary Secondary Type              Ports\n------- --------- ----------------- ------------------------------------------\n");
    }
    o
}

fn mac_table(sim: &Sim, d: usize, p: &str, arg: &str) -> String {
    let dev = sim.dev(d);
    if !dev.kind.is_switch() { return "% Invalid input detected at '^' marker.\n".into(); }
    let mut o = String::from("          Mac Address Table\n-------------------------------------------\n\nVlan    Mac Address       Type        Ports\n----    -----------       --------    -----\n\n");
    let mut entries: Vec<&MacEntry> = dev.mac_table.iter().collect();
    entries.sort_by_key(|e| (e.vlan, e.mac));
    for e in entries {
        if p.ends_with("dynamic") && (e.stat || e.sticky) { continue; }
        if p.contains("interface") { if dev.find_port(arg) != Some(e.port) { continue; } }
        if p.contains("vlan") { if arg.parse::<u16>().ok() != Some(e.vlan) { continue; } }
        o.push_str(&format!("{:>4}    {}    {}{}\n", e.vlan, mac_dotted(&e.mac), pad(if e.stat || e.sticky { "STATIC" } else { "DYNAMIC" }, 12), short_name2(&dev.ports[e.port].name)));
    }
    o
}

fn role_str(r: StpRole) -> &'static str { match r { StpRole::Root => "Root", StpRole::Desg => "Desg", StpRole::Altn => "Altn", StpRole::Back => "Back", StpRole::Disabled => "Disa" } }
fn state_str(s: StpState, rapid: bool) -> &'static str { match s { StpState::Forwarding => "FWD", StpState::Learning => "LRN", StpState::Listening => if rapid { "BLK" } else { "LIS" }, StpState::Blocking => "BLK" } }

fn show_stp(sim: &Sim, d: usize, only: Option<u16>) -> String {
    let dev = sim.dev(d);
    if !dev.kind.is_switch() { return if pt_kind(dev.kind) { "\nNo spanning tree instance exists.\n".into() } else { "No spanning tree instance exists.\n".into() }; }
    let rapid = dev.cfg.stp_mode == StpMode::Rapid;
    let mut o = String::new();
    let mut any = false;
    for (v, inst) in &dev.stp {
        if let Some(x) = only { if *v != x { continue; } }
        any = true;
        let my = (dev.stp_bridge_prio(*v), dev.base_mac);
        let base = dev.cfg.stp_prio.get(v).copied().unwrap_or(32768);
        o.push_str(&format!("VLAN{:04}\n  Spanning tree enabled protocol {}\n", v, if rapid { "rstp" } else { "ieee" }));
        o.push_str(&format!("  Root ID    Priority    {}\n             Address     {}\n", inst.root.0, mac_dotted_upper(&inst.root.1)));
        if inst.root == my { o.push_str("             This bridge is the root\n"); }
        else {
            let rp = inst.root_port.map(|p| (short_name2(&dev.ports[p].name), p + 1)).unwrap_or_default();
            o.push_str(&format!("             Cost        {}\n             Port        {}({})\n", inst.root_cost, rp.1, rp.0.replace("Fa", "FastEthernet").replace("Gi", "GigabitEthernet")));
        }
        o.push_str("             Hello Time  2 sec  Max Age 20 sec  Forward Delay 15 sec\n\n");
        o.push_str(&format!("  Bridge ID  Priority    {}  (priority {} sys-id-ext {})\n             Address     {}\n             Hello Time  2 sec  Max Age 20 sec  Forward Delay 15 sec\n             Aging Time  20\n\n", my.0, base, v, mac_dotted_upper(&my.1)));
        o.push_str("Interface        Role Sts Cost      Prio.Nbr Type\n---------------- ---- --- --------- -------- --------------------------------\n");
        let mut plist: Vec<(&usize, &_)> = inst.ports.iter().collect();
        if pt_kind(dev.kind) { plist.sort_by_key(|(p, _)| (sim.stp_port_cost(d, **p), **p)); }
        for (p, sp) in plist {
            let port = &dev.ports[*p];
            let edge = !pt_kind(dev.kind) && port.portfast.unwrap_or(dev.cfg.portfast_default) && !port.oper_trunk && !port.edge_lost;
            o.push_str(&format!("{}{} {} {}{}.{:<4} {}\n", pad(&short_name2(&port.name), 17), role_str(sp.role), state_str(sp.state, rapid), pad(&sim.stp_port_cost(d, *p).to_string(), 10), port.stp_prio, p + 1, if edge { "P2p Edge" } else { "P2p" }));
        }
        o.push('\n');
    }
    if !any { if let Some(v) = only { return format!("Spanning tree instance(s) for vlan {} does not exist.\n", v); } }
    o
}
fn stp_summary(sim: &Sim, d: usize) -> String {
    let dev = sim.dev(d);
    let rapid = dev.cfg.stp_mode == StpMode::Rapid;
    let pt = pt_kind(dev.kind);
    let roots: Vec<String> = dev.stp.iter().filter(|(v, i)| i.root == (dev.stp_bridge_prio(**v), dev.base_mac)).map(|(v, _)| if pt { dev.cfg.vlans.get(v).cloned().unwrap_or_else(|| format!("VLAN{:04}", v)) } else { format!("VLAN{:04}", v) }).collect();
    let mut o = format!("Switch is in {} mode\nRoot bridge for:{}\nExtended system ID           is enabled\nPortfast Default             is {}\nPortFast BPDU Guard Default  is {}\nPortfast BPDU Filter Default is disabled\nLoopguard Default            is disabled\nEtherChannel misconfig guard is disabled\nUplinkFast                   is disabled\nBackboneFast                 is disabled\nConfigured Pathcost method used is short\n\nName                   Blocking Listening Learning Forwarding STP Active\n---------------------- -------- --------- -------- ---------- ----------\n",
        if rapid { "rapid-pvst" } else { "pvst" },
        if roots.is_empty() { if pt { String::new() } else { " none".to_string() } } else { format!(" {}", roots.join(" ")) },
        if dev.cfg.portfast_default { "enabled" } else { "disabled" }, if dev.cfg.bpduguard_default { "enabled" } else { "disabled" });
    let (mut tb, mut tl, mut tlr, mut tf) = (0, 0, 0, 0);
    // Packet Tracer counts every up switchport as active in each listed VLAN
    let up_ports = dev.ports.iter().filter(|p| p.switchport && p.link_up && !p.shutdown).count();
    for (v, inst) in &dev.stp {
        let c = |s: StpState| inst.ports.values().filter(|p| p.state == s).count();
        let (mut b, l, lr, f) = (c(StpState::Blocking), c(StpState::Listening), c(StpState::Learning), c(StpState::Forwarding));
        if pt { b = up_ports.saturating_sub(l + lr + f); }
        tb += b; tl += l; tlr += lr; tf += f;
        o.push_str(&format!("{}{:>8} {:>9} {:>8} {:>10} {:>10}\n", pad(&format!("VLAN{:04}", v), 22), b, l, lr, f, b + l + lr + f));
    }
    let nv = if pt { if dev.cfg.vlans.is_empty() { 1 } else { dev.cfg.vlans.keys().filter(|v| **v < 1002).count() } } else { dev.stp.len() };
    o.push_str(&format!("{}---------------------- -------- --------- -------- ---------- ----------\n{}{:>8} {:>9} {:>8} {:>10} {:>10}\n", if pt { "\n" } else { "" }, pad(&format!("{} vlans", nv), 22), tb, tl, tlr, tf, tb + tl + tlr + tf));
    o
}

fn show_ip_route(sim: &Sim, d: usize, filt: Option<&str>) -> String {
    let dev = sim.dev(d);
    let pt = pt_kind(dev.kind);
    let mut o = if pt && filt.is_some() { String::new() } else { String::from("Codes: L - local, C - connected, S - static, R - RIP, M - mobile, B - BGP\n       D - EIGRP, EX - EIGRP external, O - OSPF, IA - OSPF inter area\n       N1 - OSPF NSSA external type 1, N2 - OSPF NSSA external type 2\n       E1 - OSPF external type 1, E2 - OSPF external type 2, E - EGP\n       i - IS-IS, L1 - IS-IS level-1, L2 - IS-IS level-2, ia - IS-IS inter area\n       * - candidate default, U - per-user static route, o - ODR\n       P - periodic downloaded static route\n\n") };
    if !dev.routes_enabled() {
        return match dev.cfg.default_gateway { Some(g) => format!("Default gateway is {}\n\nHost               Gateway           Last Use    Total Uses  Interface\nICMP redirect cache is empty\n", ip_str(g)), None => "Default gateway is not set\n\nHost               Gateway           Last Use    Total Uses  Interface\nICMP redirect cache is empty\n".into() };
    }
    let mut table = l3::route_table(sim, d);
    let gw_full = table.iter().find(|r| r.net == 0 && r.mask == 0).cloned();
    if let Some(f) = filt {
        table.retain(|r| match f { "connected" => r.code == "C" || r.code == "L", "static" => r.code.starts_with('S'), _ => r.code.starts_with('O') });
    }
    let def = table.iter().find(|r| r.net == 0 && r.mask == 0);
    if pt && filt == Some("connected") {
        let mut cs: Vec<&l3::Route> = table.iter().filter(|r| r.code == "C").collect();
        cs.sort_by_key(|r| (r.net, r.mask));
        for r in cs { if let Some(i) = r.iface { o.push_str(&format!(" C   {}/{}  is directly connected, {}\n", ip_str(r.net), mask_len(r.mask).unwrap(), dev.if_name(i))); } }
        return o;
    }
    if !(pt && filt.is_some()) { match &gw_full {
        Some(r) => o.push_str(&format!("Gateway of last resort is {} to network 0.0.0.0\n\n", r.nh.map(ip_str).unwrap_or_else(|| "0.0.0.0".into()))),
        None => o.push_str("Gateway of last resort is not set\n\n"),
    } }
    // group by classful network
    let mut nets: Vec<u32> = table.iter().filter(|r| !(r.net == 0 && r.mask == 0)).map(|r| r.net & classful_mask(r.net)).collect();
    nets.sort(); nets.dedup();
    for cn in nets {
        let cm = classful_mask(cn);
        let mut members: Vec<&l3::Route> = table.iter().filter(|r| !(r.net == 0 && r.mask == 0) && r.net & cm == cn).collect();
        members.sort_by_key(|r| (r.net, r.mask));
        let masks: std::collections::BTreeSet<u32> = members.iter().map(|r| r.mask).collect();
        let single_classful = members.len() == 1 && members[0].mask == cm;
        if !single_classful {
            if masks.len() > 1 { o.push_str(&format!("     {}/{} is variably subnetted, {} subnets, {} masks\n", ip_str(cn), mask_len(cm).unwrap(), members.len(), masks.len())); }
            else { o.push_str(&format!("     {}/{} is subnetted, {} subnets\n", ip_str(cn), mask_len(*masks.iter().next().unwrap()).unwrap(), members.len())); }
        }
        for r in members {
            let ind = if single_classful { "" } else { "   " };
            let pfx = if masks.len() == 1 && (if pt { filt.is_some() } else { !single_classful }) { ip_str(r.net) } else { format!("{}/{}", ip_str(r.net), mask_len(r.mask).unwrap()) };
            let code = pad(r.code, if pt { 1 } else { 2 });
            let ind = if pt && !single_classful { "   " } else { ind };
            let line = match (r.code, r.nh, r.iface) {
                ("C" | "L", _, Some(i)) => format!("{}{}    {} is directly connected, {}\n", code, ind, pfx, dev.if_name(i)),
                (_, Some(nh), Some(i)) if r.code.starts_with('O') => format!("{}{}    {} [{}/{}] via {}, 00:00:{:02}, {}\n", code, ind, pfx, r.ad, r.metric, ip_str(nh), (sim.now / SEC) % 60, dev.if_name(i)),
                (_, Some(nh), _) => format!("{}{}    {} [{}/{}] via {}\n", code, ind, pfx, r.ad, r.metric, ip_str(nh)),
                (_, None, Some(i)) => format!("{}{}    {} is directly connected, {}\n", code, ind, pfx, dev.if_name(i)),
                _ => String::new(),
            };
            o.push_str(&line);
        }
    }
    if let Some(r) = def {
        let line = match (r.nh, r.iface) {
            (Some(nh), _) if r.code.starts_with('O') => format!("{}* 0.0.0.0/0 [{}/{}] via {}, 00:00:{:02}, {}\n", if r.code == "O*E2" { "O*E2" } else { "O*" }, r.ad, r.metric, ip_str(nh), (sim.now / SEC) % 60, r.iface.map(|i| dev.if_name(i)).unwrap_or_default()),
            (Some(nh), _) => format!("S*    0.0.0.0/0 [{}/0] via {}\n", r.ad, ip_str(nh)),
            (None, Some(i)) => format!("S*    0.0.0.0/0 is directly connected, {}\n", dev.if_name(i)),
            _ => String::new(),
        };
        o.push_str(&line.replace("O*E2* ", "O*E2  "));
    }
    o
}

fn show_arp(sim: &Sim, d: usize) -> String {
    let dev = sim.dev(d);
    let mut o = String::from("Protocol  Address          Age (min)  Hardware Addr   Type   Interface\n");
    let mut rows: Vec<(u32, String)> = vec![];
    let pt = pt_kind(dev.kind);
    let (w, aw) = if pt { (16, 9) } else { (19, 3) };
    for (r, ip, _) in dev.all_ips() {
        if !dev.l3_up(r) || matches!(r, IfRef::Loop(_)) || (pt && matches!(r, IfRef::Sub(_))) { continue; }
        rows.push((ip, format!("Internet  {}{:>aw$}   {}  ARPA   {}\n", pad(&ip_str(ip), w), "-", mac_dotted_upper(&dev.if_mac(r)), dev.if_name(r), aw = aw)));
    }
    for e in &dev.arp {
        let age = (sim.now.saturating_sub(e.t)) / (60 * SEC);
        rows.push((e.ip, format!("Internet  {}{:>aw$}   {}  ARPA   {}\n", pad(&ip_str(e.ip), w), age, mac_dotted_upper(&e.mac), dev.if_name(e.iface), aw = aw)));
    }
    rows.sort_by_key(|r| r.0);
    for (_, l) in rows { o.push_str(&l); }
    o
}

fn cdp_neighbors(sim: &Sim, d: usize, detail: bool) -> String {
    let dev = sim.dev(d);
    let mut rows = vec![];
    for p in &dev.ports {
        if !p.link_up || !p.cdp || !dev.cfg.cdp_run { continue; }
        let (pd, pp) = p.peer.unwrap();
        let peer = sim.dev(pd);
        if peer.kind.is_host() || !peer.cfg.cdp_run || !peer.ports[pp].cdp { continue; }
        rows.push((p, peer, &peer.ports[pp]));
    }
    if detail {
        let mut o = String::new();
        for (_p, peer, pport) in &rows {
            let ip = peer.all_ips().into_iter().find(|(r, _, _)| peer.l3_up(*r)).map(|x| ip_str(x.1));
            let plat = match peer.kind { Kind::Router => "cisco CISCO2911/K9", Kind::Switch => "cisco 2960", _ => "cisco 3560" };
            o.push_str(&format!("\nDevice ID: {}\nEntry address(es): \n{}Platform: {},  Capabilities: {}\nInterface: {},  Port ID (outgoing port): {}\nHoldtime: 166\n\nVersion :\n{}\n\nadvertisement version: 2\nDuplex: full\n---------------------------\n",
                peer.name(), ip.map(|i| format!("  IP address : {}\n", i)).unwrap_or_default(), plat, if peer.kind == Kind::Router { "Router" } else { "Switch" }, _p.name, pport.name,
                if peer.kind == Kind::Router { "Cisco IOS Software, C2900 Software (C2900-UNIVERSALK9-M), Version 15.1(4)M4, RELEASE SOFTWARE (fc2)" } else { "Cisco IOS Software, C2960 Software (C2960-LANBASEK9-M), Version 15.0(2)SE4, RELEASE SOFTWARE (fc1)" }));
        }
        return o;
    }
    let mut o = String::from("Capability Codes: R - Router, T - Trans Bridge, B - Source Route Bridge\n                  S - Switch, H - Host, I - IGMP, r - Repeater, P - Phone\nDevice ID    Local Intrfce   Holdtme    Capability   Platform    Port ID\n");
    for (p, peer, pport) in rows {
        let (cap, plat) = match peer.kind { Kind::Router => ("R", "C2900"), Kind::Switch => ("S", "2960"), _ => ("S", "3560") };
        o.push_str(&format!("{}{}{}{}{}{}\n", pad(peer.name(), 13), pad(&short_name(&p.name), 16), pad("166", 11), pad(cap, 13), pad(plat, 12), short_name(&pport.name)));
    }
    o
}

fn psec_summary(sim: &Sim, d: usize) -> String {
    let dev = sim.dev(d);
    let mut o = String::from("Secure Port MaxSecureAddr CurrentAddr SecurityViolation Security Action\n               (Count)       (Count)        (Count)\n--------------------------------------------------------------------\n");
    let mut total = 0;
    for p in dev.ports.iter().filter(|p| p.psec.enabled) {
        let cur = p.psec.static_macs.len() + p.psec.sticky_macs.len() + p.psec.learned.len();
        total += cur;
        let act = match p.psec.violation { Viol::Shutdown => "Shutdown", Viol::Restrict => "Restrict", Viol::Protect => "Protect" };
        if dev.kind == Kind::Switch { o.push_str(&format!("{:>13}{:>9}{:>11}{:>18}{:>17}\n", short_name2(&p.name), p.psec.max, cur, p.psec.violations, act)); }
        else { o.push_str(&format!("{:>9}{:>15}{:>12}{:>18}{:>16}\n", short_name2(&p.name), p.psec.max, cur, p.psec.violations, act)); }
    }
    if dev.kind == Kind::Switch { o.push_str("----------------------------------------------------------------------\n"); return o; }
    o.push_str(&format!("----------------------------------------------------------------------\nTotal Addresses in System (excluding one mac per port)     : {}\nMax Addresses limit in System (excluding one mac per port) : 1024\n", total.saturating_sub(dev.ports.iter().filter(|p| p.psec.enabled).count())));
    o
}
fn psec_iface(sim: &Sim, d: usize, p: usize) -> String {
    let port = &sim.dev(d).ports[p];
    let ps = &port.psec;
    let status = if !ps.enabled { "Secure-down" } else if port.err_disabled.is_some() { "Secure-shutdown" } else if port.link_up { "Secure-up" } else { "Secure-down" };
    let last = ps.last_src.map(|(m, v)| format!("{}:{}", mac_dotted(&m), v)).unwrap_or_else(|| "0000.0000.0000:0".into());
    format!("Port Security              : {}\nPort Status                : {}\nViolation Mode             : {}\nAging Time                 : 0 mins\nAging Type                 : Absolute\nSecureStatic Address Aging : Disabled\nMaximum MAC Addresses      : {}\nTotal MAC Addresses        : {}\nConfigured MAC Addresses   : {}\nSticky MAC Addresses       : {}\nLast Source Address:Vlan   : {}\nSecurity Violation Count   : {}\n",
        yesno(ps.enabled), status, match ps.violation { Viol::Shutdown => "Shutdown", Viol::Restrict => "Restrict", Viol::Protect => "Protect" }, ps.max,
        ps.static_macs.len() + ps.sticky_macs.len() + ps.learned.len(), ps.static_macs.len(), ps.sticky_macs.len(), last, ps.violations)
}
fn psec_addr(sim: &Sim, d: usize) -> String {
    let dev = sim.dev(d);
    let mut o = String::from(if dev.kind == Kind::Switch { "               Secure Mac Address Table\n-----" } else { "\t\tSecure Mac Address Table\n-----" });
    o.push_str("------------------------------------------------------------------------\nVlan    Mac Address       Type                          Ports   Remaining Age\n                                                                   (mins)\n----    -----------       ----                          -----   -------------\n");
    let mut n: usize = 0;
    for p in &dev.ports {
        for (m, v, t) in p.psec.static_macs.iter().map(|x| (x.0, x.1, "SecureConfigured")).chain(p.psec.sticky_macs.iter().map(|x| (x.0, x.1, "SecureSticky"))).chain(p.psec.learned.iter().map(|x| (x.0, x.1, "SecureDynamic"))) {
            n += 1;
            o.push_str(&format!("{:>4}    {}    {}{}        -\n", v, mac_dotted_upper(&m), pad(t, 30), short_name2(&p.name)));
        }
    }
    o.push_str(&format!("-----------------------------------------------------------------------------\nTotal Addresses in System (excluding one mac per port)     : {}\nMax Addresses limit in System (excluding one mac per port) : 1024\n", if dev.kind == Kind::Switch { n.saturating_sub(dev.ports.iter().filter(|p| p.psec.enabled).count()) } else { n }));
    o
}

fn wc_str(a: (u32, u32)) -> String {
    if a.1 == 0xffffffff { "any".into() } else if a.1 == 0 { format!("host {}", ip_str(a.0)) } else { format!("{} {}", ip_str(a.0), ip_str(a.1)) }
}
fn port_str(p: &PortMatch) -> String {
    let name = |n: u16| match n { 80 => "www".to_string(), 23 => "telnet".into(), 21 => "ftp".into(), 25 => "smtp".into(), 53 => "domain".into(), 22 => "22".into(), x => x.to_string() };
    match p { PortMatch::Any => String::new(), PortMatch::Eq(x) => format!(" eq {}", name(*x)), PortMatch::Neq(x) => format!(" neq {}", name(*x)), PortMatch::Gt(x) => format!(" gt {}", name(*x)), PortMatch::Lt(x) => format!(" lt {}", name(*x)), PortMatch::Range(a, b) => format!(" range {} {}", name(*a), name(*b)) }
}
pub fn acl_entry_text(e: &AclEntry) -> String {
    if let Some(r) = &e.remark { return format!("remark {}", r); }
    let act = if e.permit { "permit" } else { "deny" };
    if !e.extended {
        let base = if e.src.1 == 0xffffffff { format!("{} any", act) } else if e.src.1 == 0 { format!("{} host {}", act, ip_str(e.src.0)) } else { format!("{} {} {}", act, ip_str(e.src.0), ip_str(e.src.1)) };
        return if e.log { format!("{} log", base) } else { base };
    }
    let proto = match e.proto { AclProto::Ip => "ip", AclProto::Icmp => "icmp", AclProto::Tcp => "tcp", AclProto::Udp => "udp" };
    let mut s = format!("{} {} {}{} {}{}", act, proto, wc_str(e.src), port_str(&e.sport), wc_str(e.dst), port_str(&e.dport));
    if e.established { s.push_str(" established"); }
    if let Some(t) = &e.icmp_type { s.push(' '); s.push_str(t); }
    if e.log { s.push_str(" log"); }
    s
}
fn show_acls(sim: &Sim, d: usize, only: Option<String>) -> String {
    let dev = sim.dev(d);
    let mut o = String::new();
    let mut acls: Vec<&Acl> = dev.cfg.acls.values().collect();
    acls.sort_by_key(|a| (a.name.parse::<u32>().unwrap_or(u32::MAX), a.name.clone()));
    for a in acls {
        if let Some(n) = &only { if &a.name != n { continue; } }
        o.push_str(&format!("{} IP access list {}\n", if a.extended { "Extended" } else { "Standard" }, a.name));
        for e in a.entries.iter().filter(|e| e.remark.is_none()) {
            o.push_str(&format!("    {} {}{}\n", e.seq, acl_entry_text(e), if e.hits > 0 { format!(" ({} match(es))", e.hits) } else { String::new() }));
        }
    }
    o
}

// ---------------- running-config ----------------
fn pw_out(sim: &Sim, d: usize, pw: &str, plain: bool) -> String {
    if plain { return pw.to_string(); }
    if sim.dev(d).cfg.pw_encryption { format!("7 {}", type7(pw, (pw.len() % 10) as u8 + 2)) } else { pw.to_string() }
}

pub fn interface_block(sim: &Sim, d: usize, r: IfRef, plain: bool) -> String {
    let _ = plain;
    let dev = sim.dev(d);
    let mut o = format!("interface {}\n", dev.if_name(r));
    match r {
        IfRef::Port(p) => {
            let port = &dev.ports[p];
            if !port.desc.is_empty() { o.push_str(&format!(" description {}\n", port.desc)); }
            if port.switchport {
                if dev.kind == Kind::L3Switch {
                    match port.encap { Encap::Dot1q => o.push_str(" switchport trunk encapsulation dot1q\n"), Encap::Isl => o.push_str(" switchport trunk encapsulation isl\n"), Encap::Auto => {} }
                }
                if port.access_vlan != 1 { o.push_str(&format!(" switchport access vlan {}\n", port.access_vlan)); }
                if port.native != 1 { o.push_str(&format!(" switchport trunk native vlan {}\n", port.native)); }
                if !port.allowed.is_all() { let r = port.allowed.to_ranges(); o.push_str(&format!(" switchport trunk allowed vlan {}\n", if r.is_empty() { "none".into() } else { r })); }
                match port.mode { SwMode::Access if port.mode_set => o.push_str(" switchport mode access\n"), SwMode::Trunk => o.push_str(" switchport mode trunk\n"), SwMode::DynDesirable => o.push_str(" switchport mode dynamic desirable\n"), _ => {} }
                if port.nonegotiate { o.push_str(" switchport nonegotiate\n"); }
                if let Some(v) = port.voice_vlan { o.push_str(&format!(" switchport voice vlan {}\n", v)); }
                let ps = &port.psec;
                if ps.enabled { o.push_str(" switchport port-security\n"); }
                if ps.max != 1 { o.push_str(&format!(" switchport port-security maximum {}\n", ps.max)); }
                for (m, _) in &ps.static_macs { o.push_str(&format!(" switchport port-security mac-address {}\n", mac_dotted_upper(m))); }
                if ps.sticky { o.push_str(" switchport port-security mac-address sticky \n"); }
                if dev.kind != Kind::Switch { for (m, _) in &ps.sticky_macs { o.push_str(&format!(" switchport port-security mac-address sticky {}\n", mac_dotted_upper(m))); } }
                match ps.violation { Viol::Restrict => o.push_str(" switchport port-security violation restrict \n"), Viol::Protect => o.push_str(" switchport port-security violation protect \n"), Viol::Shutdown => {} }
                if dev.kind == Kind::Switch { for (m, _) in &ps.sticky_macs { o.push_str(&format!(" switchport port-security mac-address sticky {}\n", mac_dotted_upper(m))); } }
                if port.speed != "auto" { o.push_str(&format!(" speed {}\n", port.speed)); }
                if port.duplex != "auto" { o.push_str(&format!(" duplex {}\n", port.duplex)); }
                if port.shutdown { o.push_str(" shutdown\n"); }
                match port.portfast { Some(true) => o.push_str(" spanning-tree portfast\n"), Some(false) => o.push_str(" spanning-tree portfast disable\n"), None => {} }
                match port.bpduguard { Some(true) => o.push_str(" spanning-tree bpduguard enable\n"), Some(false) => o.push_str(" spanning-tree bpduguard disable\n"), None => {} }
                if let Some(c) = port.stp_cost { o.push_str(&format!(" spanning-tree cost {}\n", c)); }
                if port.stp_prio != 128 { o.push_str(&format!(" spanning-tree port-priority {}\n", port.stp_prio)); }
                if !port.cdp { o.push_str(" no cdp enable\n"); }
            } else {
                if dev.kind == Kind::L3Switch { o.push_str(" no switchport\n"); }
                l3_lines(&mut o, &port.l3, true);
                if dev.kind != Kind::L3Switch || true {
                    if port.duplex != "auto" || dev.kind == Kind::Router { o.push_str(&format!(" duplex {}\n", port.duplex)); }
                    if port.speed != "auto" || dev.kind == Kind::Router { o.push_str(&format!(" speed {}\n", port.speed)); }
                }
                if port.shutdown { o.push_str(" shutdown\n"); }
            }
        }
        IfRef::Sub(i) => {
            let s = &dev.subifs[i];
            if !s.l3.desc.is_empty() { o.push_str(&format!(" description {}\n", s.l3.desc)); }
            if let Some(v) = s.encap { o.push_str(&format!(" encapsulation dot1Q {}{}\n", v, if s.native { " native" } else { "" })); }
            let mut l = s.l3.clone(); l.desc.clear();
            l3_lines(&mut o, &l, false);
            if s.l3.shutdown { o.push_str(" shutdown\n"); }
        }
        IfRef::Svi(v) => {
            let s = dev.svis.iter().find(|s| s.vlan == v).unwrap();
            if !s.l3.desc.is_empty() { o.push_str(&format!(" description {}\n", s.l3.desc)); }
            let mut l = s.l3.clone(); l.desc.clear();
            l3_lines(&mut o, &l, true);
            if s.l3.shutdown { o.push_str(" shutdown\n"); }
        }
        IfRef::Loop(n) => {
            let l = &dev.loopbacks.iter().find(|l| l.num == n).unwrap().l3;
            if !l.desc.is_empty() { o.push_str(&format!(" description {}\n", l.desc)); }
            let mut x = l.clone(); x.desc.clear();
            l3_lines(&mut o, &x, true);
            if l.shutdown { o.push_str(" shutdown\n"); }
        }
    }
    o.push_str("!\n");
    o
}
fn l3_lines(o: &mut String, l: &L3, no_ip_line: bool) {
    if !l.desc.is_empty() { o.push_str(&format!(" description {}\n", l.desc)); }
    match l.ip {
        Some((ip, m)) => o.push_str(&format!(" ip address {} {}\n", ip_str(ip), ip_str(m))),
        None if l.dhcp => o.push_str(" ip address dhcp\n"),
        None if no_ip_line => o.push_str(" no ip address\n"),
        None => {}
    }
    for (ip, m) in &l.secondary { o.push_str(&format!(" ip address {} {} secondary\n", ip_str(*ip), ip_str(*m))); }
    for h in &l.helpers { o.push_str(&format!(" ip helper-address {}\n", ip_str(*h))); }
    if let Some(a) = &l.acl_in { o.push_str(&format!(" ip access-group {} in\n", a)); }
    if let Some(a) = &l.acl_out { o.push_str(&format!(" ip access-group {} out\n", a)); }
    match l.nat { 1 => o.push_str(" ip nat inside\n"), 2 => o.push_str(" ip nat outside\n"), _ => {} }
    for x in &l.extra { o.push_str(&format!(" {}\n", x)); }
}
fn line_block(sim: &Sim, d: usize, head: &str, l: &Line, plain: bool, is_con: bool) -> String {
    let mut o = format!("{}\n", head);
    if let Some(a) = &l.access_class { o.push_str(&format!(" access-class {} in\n", a)); }
    if let Some((m, s)) = l.exec_timeout { o.push_str(&format!(" exec-timeout {} {}\n", m, s)); }
    if let Some(p) = l.privilege { o.push_str(&format!(" privilege level {}\n", p)); }
    if let Some(p) = &l.password { o.push_str(&format!(" password {}\n", pw_out(sim, d, p, plain))); }
    if l.logging_sync { o.push_str(" logging synchronous\n"); }
    match l.login { LoginMode::Line => o.push_str(" login\n"), LoginMode::Local => o.push_str(" login local\n"), LoginMode::None => if !is_con && head.starts_with("line vty") { o.push_str(" no login\n"); } }
    if let Some(t) = &l.transport { o.push_str(&format!(" transport input {}\n", t)); }
    o
}

// `plain` = keep secrets in clear (for save files / startup replay); otherwise display form.
pub fn running_config(sim: &Sim, d: usize, plain: bool) -> String {
    let dev = sim.dev(d);
    let c = &dev.cfg;
    let router = dev.kind == Kind::Router;
    let mut o = String::from("!\n");
    o.push_str(&format!("version {}\n", if router { "15.1" } else { "12.2" }));
    o.push_str("no service timestamps log datetime msec\nno service timestamps debug datetime msec\n");
    o.push_str(if c.pw_encryption { "service password-encryption\n" } else { "no service password-encryption\n" });
    o.push_str(&format!("!\nhostname {}\n!\n", c.hostname));
    let pt = pt_kind(dev.kind);
    if pt { o.push_str("!\n!\n"); }
    if let Some((a, b, w)) = c.login_block { o.push_str(&format!("login block-for {} attempts {} within {}\n!\n", a, b, w)); }
    if let Some(m) = c.min_pw_len { o.push_str(&format!("security passwords min-length {}\n", m)); }
    if let Some(s) = &c.enable_secret { o.push_str(&format!("enable secret {}\n", if plain { format!("0 {}", s) } else { format!("5 {}", fake_md5crypt(s)) })); }
    if let Some(p) = &c.enable_password { o.push_str(&format!("enable password {}\n", pw_out(sim, d, p, plain))); }
    if pt { o.push_str(if router { "!\n!\n" } else { "!\n!\n!\n" }); } else { o.push_str("!\n!\n!\n!\n!\n"); }
    for (a, b) in &c.dhcp_excluded { if a == b { o.push_str(&format!("ip dhcp excluded-address {}\n", ip_str(*a))); } else { o.push_str(&format!("ip dhcp excluded-address {} {}\n", ip_str(*a), ip_str(*b))); } }
    if !c.dhcp_excluded.is_empty() { o.push_str("!\n"); }
    for p in &c.dhcp_pools {
        o.push_str(&format!("ip dhcp pool {}\n", p.name));
        if let Some((n, m)) = p.network { o.push_str(&format!(" network {} {}\n", ip_str(n), ip_str(m))); }
        if let Some(r) = p.router { o.push_str(&format!(" default-router {}\n", ip_str(r))); }
        if let Some(r) = p.dns { o.push_str(&format!(" dns-server {}\n", ip_str(r))); }
        if let Some(r) = &p.domain { o.push_str(&format!(" domain-name {}\n", r)); }
    }
    if !c.dhcp_pools.is_empty() || router { o.push_str("!\n!\n!\n"); }
    if router || dev.kind == Kind::L3Switch {
        if router { o.push_str("ip cef\n"); }
        if dev.kind == Kind::L3Switch && c.ip_routing { o.push_str("ip routing\n"); }
        if router { o.push_str("no ipv6 cef\n"); }
        o.push_str("!\n!\n!\n");
    }
    for u in &c.users {
        let pr = u.privilege.map(|p| format!(" privilege {}", p)).unwrap_or_default();
        if u.pw.is_empty() { o.push_str(&format!("username {}{}\n", u.name, pr)); continue; }
        if u.secret { o.push_str(&format!("username {}{} secret {}\n", u.name, pr, if plain { format!("0 {}", u.pw) } else { format!("5 {}", fake_md5crypt(&u.pw)) })); }
        else { o.push_str(&format!("username {}{} password {}\n", u.name, pr, pw_out(sim, d, &u.pw, plain))); }
    }
    if !c.users.is_empty() { o.push_str("!\n"); }
    if router { o.push_str(&format!("!\nlicense udi pid CISCO2911/K9 sn FTX1524{}-\n{}", &mac_dotted_upper(&dev.base_mac).replace('.', "")[8..], "!\n".repeat(if pt { 11 } else { 3 }))); }
    if let Some(dn) = &c.domain { if plain { o.push_str(&format!("ip domain-name {}\n", dn)); } }
    if let Some(bits) = c.rsa_bits { if plain { o.push_str(&format!("crypto key generate rsa general-keys modulus {}\n", bits)); } }
    let ssh_lines = |o: &mut String| {
        if let Some(v) = c.ssh_version { o.push_str(&format!("ip ssh version {}\n", v)); }
        if let Some(v) = c.ssh_timeout { o.push_str(&format!("ip ssh time-out {}\n", v)); }
        if let Some(v) = c.ssh_retries { o.push_str(&format!("ip ssh authentication-retries {}\n", v)); }
    };
    if pt { ssh_lines(&mut o); }
    if !c.domain_lookup { o.push_str("no ip domain-lookup\n"); }
    if let Some(dn) = &c.domain { if !plain { o.push_str(&format!("ip domain-name {}\n", dn)); } }
    for n in &c.name_servers { o.push_str(&format!("ip name-server {}\n", ip_str(*n))); }
    if !pt { ssh_lines(&mut o); }
    if !(pt && !router) { o.push_str("!\n!\n"); }
    if router && !plain { o.push_str("spanning-tree mode pvst\n!\n!\n!\n!\n!\n!\n"); }
    if dev.kind.is_switch() {
        for cz in &c.errdisable_causes { o.push_str(&format!("errdisable recovery cause {}\n", cz)); }
        if let Some(iv) = c.errdisable_interval { o.push_str(&format!("errdisable recovery interval {}\n", iv)); }
        o.push_str(&format!("spanning-tree mode {}\n", if c.stp_mode == StpMode::Rapid { "rapid-pvst" } else { "pvst" }));
        if c.portfast_default { o.push_str("spanning-tree portfast default\n"); }
        if c.bpduguard_default { o.push_str("spanning-tree portfast bpduguard default\n"); }
        o.push_str("spanning-tree extend system-id\n");
        for (v, p) in &c.stp_prio { o.push_str(&format!("spanning-tree vlan {} priority {}\n", v, p)); }
        o.push_str("!\n");
        if plain {
            for (v, n) in &c.vlans {
                if *v == 1 || (1002..=1005).contains(v) { continue; }
                o.push_str(&format!("vlan {}\n name {}\n!\n", v, n));
            }
        }
    }
    if router && !pt { o.push_str("!\n!\n!\n!\n"); }
    for (i, _) in dev.ports.iter().enumerate() {
        o.push_str(&interface_block(sim, d, IfRef::Port(i), plain));
        for (j, s) in dev.subifs.iter().enumerate() { if s.parent == i { o.push_str(&interface_block(sim, d, IfRef::Sub(j), plain)); } }
    }
    for l in &dev.loopbacks { o.push_str(&interface_block(sim, d, IfRef::Loop(l.num), plain)); }
    for s in &dev.svis { o.push_str(&interface_block(sim, d, IfRef::Svi(s.vlan), plain)); }
    if router && !plain { o.push_str("interface Vlan1\n no ip address\n shutdown\n!\n"); }
    for op in &c.ospf {
        o.push_str(&format!("router ospf {}\n", op.pid));
        if let Some(r) = op.router_id { o.push_str(&format!(" router-id {}\n", ip_str(r))); }
        o.push_str(" log-adjacency-changes\n");
        if let Some(r) = op.auto_cost_ref { o.push_str(&format!(" auto-cost reference-bandwidth {}\n", r)); }
        if op.passive_default { o.push_str(" passive-interface default\n"); }
        for p in &op.passive { o.push_str(&format!(" {}passive-interface {}\n", if op.passive_default { "no " } else { "" }, p)); }
        for n in &op.networks { o.push_str(&format!(" network {} {} area {}\n", ip_str(n.net), ip_str(n.wildcard), n.area)); }
        if op.default_originate { o.push_str(" default-information originate\n"); }
        o.push_str("!\n");
    }
    let route_lines = |o: &mut String| {
        if dev.routes_enabled() || router { o.push_str("ip classless\n"); }
        if let Some(g) = c.default_gateway { o.push_str(&format!("ip default-gateway {}\n", ip_str(g))); }
        for r in &c.routes {
            let mut s = format!("ip route {} {}", ip_str(r.net), ip_str(r.mask));
            if let Some(i) = &r.iface { s.push(' '); s.push_str(i); }
            if let Some(n) = r.nh { s.push(' '); s.push_str(&ip_str(n)); }
            if r.ad != 1 { s.push_str(&format!(" {}", r.ad)); }
            if r.permanent { s.push_str(" permanent"); }
            o.push_str(&s); o.push('\n');
        }
    };
    let nat_lines = |o: &mut String| {
        for p in &c.nat_pools { o.push_str(&format!("ip nat pool {} {} {} netmask {}\n", p.name, ip_str(p.start), ip_str(p.end), ip_str(p.mask))); }
        for r in &c.nat_rules {
            let tgt = match (&r.pool, &r.iface) { (Some(p), _) => format!("pool {}", p), (_, Some(i)) => format!("interface {}", i), _ => String::new() };
            o.push_str(&format!("ip nat inside source list {} {}{}\n", r.acl, tgt, if r.overload { " overload" } else { "" }));
        }
        for s in &c.nat_static { o.push_str(&format!("ip nat inside source static {} {}\n", ip_str(s.local), ip_str(s.global))); }
    };
    if pt && router { nat_lines(&mut o); route_lines(&mut o); } else { route_lines(&mut o); nat_lines(&mut o); }
    if router { o.push_str("!\nip flow-export version 9\n"); }
    if !(pt && !router) { o.push_str("!\n!\n"); }
    let mut acls: Vec<&Acl> = c.acls.values().collect();
    acls.sort_by_key(|a| (a.named, a.name.parse::<u32>().unwrap_or(0), a.name.clone()));
    for a in acls {
        if a.named {
            o.push_str(&format!("ip access-list {} {}\n", if a.extended { "extended" } else { "standard" }, a.name));
            for e in &a.entries { o.push_str(&format!(" {}\n", acl_entry_text(e))); }
        } else {
            for e in &a.entries { o.push_str(&format!("access-list {} {}\n", a.name, acl_entry_text(e))); }
        }
    }
    if !c.acls.is_empty() { o.push_str("!\n"); }
    if let Some(b) = &c.banner_motd { o.push_str(&format!("banner motd ^C{}^C\n", b)); }
    if let Some(b) = &c.banner_login { o.push_str(&format!("banner login ^C{}^C\n", b)); }
    if router { if c.cdp_run { o.push_str("cdp run\n"); } } else if !c.cdp_run { o.push_str("no cdp run\n"); }
    if c.http_server { o.push_str("ip http server\n"); }
    o.push_str(if pt { "!\n!\n!\n!\n" } else { "!\n!\n!\n" });
    o.push_str(&line_block(sim, d, "line con 0", &c.con, plain, true));
    o.push_str("!\n");
    if router { o.push_str(&line_block(sim, d, "line aux 0", &c.aux, plain, true)); o.push_str("!\n"); }
    // group identical vty lines like IOS ("line vty 0 4", "line vty 5 15")
    let mut groups: Vec<(usize, usize)> = vec![];
    let count = if dev.kind.is_switch() { 16 } else { c.vty_count.max(5) };
    let mut start = 0;
    for i in 1..=count {
        let boundary = i == count || i == 5 || !same_line(&c.vty[i], &c.vty[start]);
        if boundary { groups.push((start, i - 1)); start = i; }
    }
    for (lo, hi) in groups {
        o.push_str(&line_block(sim, d, &format!("line vty {} {}", lo, hi), &c.vty[lo], plain, false).replace("line vty 0 0\n", "line vty 0\n"));
    }
    o.push_str(if dev.kind == Kind::Switch { "!\n!\n!\n!\nend\n\n" } else { "!\n!\n!\nend\n\n" });
    if plain {
        // plain form also needs the banner text verbatim with a safe delimiter
        if let Some(b) = &c.banner_motd { o = o.replace(&format!("banner motd ^C{}^C\n", b), &format!("banner motd \u{F8FF}{}\u{F8FF}\n", b)); }
        if let Some(b) = &c.banner_login { o = o.replace(&format!("banner login ^C{}^C\n", b), &format!("banner login \u{F8FF}{}\u{F8FF}\n", b)); }
    }
    o
}
fn same_line(a: &Line, b: &Line) -> bool {
    a.password == b.password && a.login == b.login && a.transport == b.transport && a.exec_timeout == b.exec_timeout && a.logging_sync == b.logging_sync && a.access_class == b.access_class && a.privilege == b.privilege
}
// Startup-config is stored in plain form; show it the way IOS would display it.
fn display_config(sim: &Sim, d: usize, plain_text: &str) -> String {
    let mut tmp = sim.clone();
    tmp.quiet = true;
    let kind = tmp.dev(d).kind;
    let base = tmp.dev(d).base_mac;
    let mut fresh = Device::new(d, kind, kind.default_prefix(), base);
    fresh.ports = tmp.dev(d).ports.iter().map(|p| { let mut q = Port::new(&p.name, &p.short, p.gig, p.mac, kind.is_switch()); q.encap = p.encap; if kind == Kind::Switch { q.encap = Encap::Dot1q; } if kind.is_host() || kind == Kind::Router { q.shutdown = kind.is_host(); } q }).collect();
    tmp.devs[d] = Some(fresh);
    crate::cmds::apply_config(&mut tmp, d, plain_text);
    running_config(&tmp, d, false)
}
