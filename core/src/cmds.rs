// IOS command table and handlers.
use crate::cli::*;
use crate::device::*;
use crate::l3;
use crate::sim::*;
use crate::util::*;
use crate::jobs::Style;

// (modes, pattern). Modes: U user exec, P privileged exec, C global config, I interface,
// S sub-interface, L line, V vlan, D dhcp pool, R router ospf, A std ACL, E ext ACL.
pub const PATTERNS: &[(&str, &str)] = &[
    ("UP", "enable"), ("UP", "exit"), ("UP", "logout"), ("P", "disable"),
    ("P", "configure terminal"),
    ("P", "copy running-config startup-config"), ("P", "copy startup-config running-config"),
    ("P", "write"), ("P", "write memory"), ("P", "write erase"), ("P", "erase startup-config"), ("P", "erase nvram:"), ("P", "reload"),
    ("UP", "ping <A.B.C.D>"), ("UP", "ping <A.B.C.D> repeat <1-2147483647>"), ("UP", "ping <A.B.C.D> size <36-18024>"),
    ("P", "ping <A.B.C.D> source <A.B.C.D>"), ("P", "ping <A.B.C.D> source <IF>"), ("P", "ping"),
    ("UP", "traceroute <A.B.C.D>"), ("UP", "telnet <A.B.C.D>"), ("UP", "ssh -l <WORD> <A.B.C.D>"),
    ("P", "clear mac address-table dynamic"), ("P", "clear mac-address-table dynamic"), ("P", "clear arp-cache"),
    ("P", "clear ip nat translation *"), ("P", "clear ip ospf process"), ("P", "clear counters"),
    ("UP", "terminal length <0-512>"), ("UP", "terminal monitor"), ("P", "clock set <LINE>"),
    ("UP", "show version"), ("P", "show running-config"), ("P", "show running-config interface <IF>"), ("P", "show startup-config"),
    ("UP", "show ip interface brief"), ("UP", "show ip interface"), ("UP", "show ip interface <IF>"), ("UP", "show interfaces"), ("UP", "show interfaces <IF>"),
    ("UP", "show interfaces status"), ("UP", "show interfaces trunk"), ("UP", "show interfaces <IF> switchport"),
    ("UP", "show vlan"), ("UP", "show vlan brief"), ("UP", "show vlan id <1-4094>"),
    ("UP", "show mac address-table"), ("UP", "show mac address-table dynamic"), ("UP", "show mac address-table interface <IF>"),
    ("UP", "show mac address-table vlan <1-4094>"), ("UP", "show mac-address-table"),
    ("UP", "show spanning-tree"), ("UP", "show spanning-tree vlan <1-4094>"), ("UP", "show spanning-tree summary"),
    ("UP", "show ip route"), ("UP", "show ip route {connected|static|ospf}"), ("UP", "show ip arp"), ("UP", "show arp"),
    ("UP", "show cdp neighbors"), ("UP", "show cdp neighbors detail"), ("UP", "show cdp"),
    ("P", "show port-security"), ("P", "show port-security interface <IF>"), ("P", "show port-security address"),
    ("UP", "show ip ssh"), ("UP", "show ssh"), ("UP", "show users"),
    ("UP", "show access-lists"), ("UP", "show access-lists <WORD>"), ("UP", "show ip access-lists"),
    ("P", "show ip dhcp binding"), ("P", "show ip dhcp pool"), ("P", "show ip nat translations"),
    ("UP", "show ip ospf neighbor"), ("UP", "show ip ospf"), ("UP", "show ip protocols"),
    ("UP", "show clock"), ("UP", "show history"), ("UP", "show vtp status"), ("UP", "show flash:"), ("UP", "show flash"),
    ("UP", "show dtp"), ("P", "show errdisable recovery"), ("P", "show crypto key mypubkey rsa"),
    // global config
    ("C", "hostname <WORD>"), ("C", "hostname"),
    ("C", "enable secret <LINE>"), ("C", "enable secret"), ("C", "enable password <LINE>"), ("C", "enable password"),
    ("C", "service password-encryption"), ("C", "service timestamps <LINE>"),
    ("C", "banner motd <LINE>"), ("C", "banner motd"), ("C", "banner login <LINE>"), ("C", "banner login"),
    ("C", "ip domain-name <WORD>"), ("C", "ip domain-name"), ("C", "ip domain name <WORD>"), ("C", "ip domain-lookup"), ("C", "ip domain lookup"),
    ("C", "ip name-server <A.B.C.D>"), ("C", "ip routing"), ("C", "ip default-gateway <A.B.C.D>"), ("C", "ip default-gateway"),
    ("C", "ip route <A.B.C.D> <A.B.C.D> <A.B.C.D> [<1-255>] [permanent]"),
    ("C", "ip route <A.B.C.D> <A.B.C.D> <IF> [<A.B.C.D>] [<1-255>] [permanent]"),
    ("C", "username <WORD> <LINE>"), ("C", "username <WORD>"),
    ("C", "crypto key generate rsa"), ("C", "crypto key generate rsa general-keys"),
    ("C", "crypto key generate rsa [general-keys] modulus <360-4096>"), ("C", "crypto key zeroize rsa"),
    ("C", "ip ssh version {1|2}"), ("C", "ip ssh version"), ("C", "ip ssh time-out <1-120>"), ("C", "ip ssh authentication-retries <0-5>"),
    ("C", "interface <IF>"), ("C", "interface range <RANGE>"),
    ("C", "line console <0-0>"), ("C", "line vty <0-15> [<1-15>]"), ("C", "line aux <0-0>"),
    ("C", "vlan <VLIST>"),
    ("C", "spanning-tree mode {pvst|rapid-pvst}"), ("C", "spanning-tree vlan <VLIST> priority <0-61440>"), ("C", "spanning-tree vlan <VLIST> priority"),
    ("C", "spanning-tree vlan <VLIST> root {primary|secondary}"), ("C", "spanning-tree vlan <VLIST>"),
    ("C", "spanning-tree portfast default"), ("C", "spanning-tree portfast bpduguard default"), ("C", "spanning-tree extend system-id"),
    ("C", "vtp mode {server|client|transparent}"), ("C", "vtp domain <WORD>"), ("C", "vtp password <WORD>"),
    ("C", "ip dhcp pool <WORD>"), ("C", "ip dhcp excluded-address <A.B.C.D> [<A.B.C.D>]"),
    ("C", "access-list <1-2699> <LINE>"), ("C", "access-list <1-2699>"), ("C", "ip access-list {standard|extended} <WORD>"),
    ("C", "router ospf <1-65535>"),
    ("C", "ip nat inside source list <WORD> interface <IF> [overload]"), ("C", "ip nat inside source list <WORD> pool <WORD> [overload]"),
    ("C", "ip nat inside source static <A.B.C.D> <A.B.C.D>"), ("C", "ip nat pool <WORD> <A.B.C.D> <A.B.C.D> netmask <A.B.C.D>"),
    ("C", "cdp run"), ("C", "errdisable recovery cause <WORD>"), ("C", "errdisable recovery interval <30-86400>"), ("C", "login block-for <1-65535> attempts <1-65535> within <1-65535>"), ("C", "security passwords min-length <0-16>"),
    ("C", "ip http server"), ("C", "ip http secure-server"), ("C", "mac address-table static <H.H.H> vlan <1-4094> interface <IF>"),
    ("C", "version <WORD>"), ("C", "ip cef"), ("C", "ipv6 cef"), ("C", "license <LINE>"), ("C", "ip classless"), ("C", "ip flow-export <LINE>"),
    ("C", "logging <LINE>"), ("C", "clock timezone <LINE>"), ("C", "boot-start-marker"), ("C", "boot-end-marker"),
    // interface
    ("IS", "description <LINE>"), ("IS", "description"), ("IS", "shutdown"),
    ("IS", "ip address <A.B.C.D> <A.B.C.D> [secondary]"), ("IS", "ip address dhcp"), ("IS", "ip address"),
    ("I", "duplex {auto|full|half}"), ("I", "speed {10|100|1000|auto}"), ("I", "mdix auto"), ("IS", "bandwidth <1-10000000>"),
    ("I", "switchport"), ("I", "switchport mode {access|trunk}"), ("I", "switchport mode dynamic {auto|desirable}"), ("I", "switchport mode"),
    ("I", "switchport access vlan <1-4094>"), ("I", "switchport access vlan"),
    ("I", "switchport trunk native vlan <1-4094>"), ("I", "switchport trunk native vlan"),
    ("I", "switchport trunk allowed vlan <VLIST>"), ("I", "switchport trunk allowed vlan {add|remove|except} <VLIST>"),
    ("I", "switchport trunk allowed vlan {all|none}"), ("I", "switchport trunk allowed vlan"),
    ("I", "switchport trunk encapsulation {dot1q|isl|negotiate}"), ("I", "switchport nonegotiate"), ("I", "switchport voice vlan <1-4094>"),
    ("I", "switchport port-security"), ("I", "switchport port-security maximum <1-132>"), ("I", "switchport port-security maximum"),
    ("I", "switchport port-security violation {protect|restrict|shutdown}"), ("I", "switchport port-security violation"),
    ("I", "switchport port-security mac-address sticky"), ("I", "switchport port-security mac-address sticky <H.H.H>"),
    ("I", "switchport port-security mac-address <H.H.H>"),
    ("I", "spanning-tree portfast"), ("I", "spanning-tree portfast {trunk|disable}"), ("I", "spanning-tree bpduguard {enable|disable}"),
    ("I", "spanning-tree cost <1-200000000>"), ("I", "spanning-tree port-priority <0-240>"),
    ("IS", "ip helper-address <A.B.C.D>"), ("IS", "ip helper-address"), ("IS", "ip access-group <WORD> {in|out}"), ("IS", "ip nat {inside|outside}"),
    ("I", "cdp enable"), ("IS", "ip redirects"), ("IS", "ip unreachables"), ("IS", "ip proxy-arp"), ("IS", "ip directed-broadcast"), ("I", "clock rate <1200-8000000>"), ("IS", "ip ospf cost <1-65535>"), ("IS", "ip ospf cost"), ("IS", "ip ospf hello-interval"), ("IS", "ip ospf dead-interval"), ("IS", "ip ospf priority"), ("IS", "ip ospf network"), ("IS", "bandwidth"), ("IS", "ip ospf hello-interval <1-65535>"), ("IS", "ip ospf dead-interval <1-65535>"), ("IS", "ip ospf priority <0-255>"), ("IS", "ip ospf network {point-to-point|broadcast}"),
    ("S", "encapsulation dot1Q <1-4094> [native]"),
    // line
    ("L", "password <LINE>"), ("L", "password"), ("L", "login"), ("L", "login local"),
    ("L", "transport input {ssh|telnet|all|none|ssh+telnet|telnet+ssh}"), ("L", "exec-timeout <0-35791> [<0-2147483>]"),
    ("L", "logging synchronous"), ("L", "access-class <WORD> in"), ("L", "privilege level <0-15>"),
    // vlan
    ("V", "name <WORD>"),
    // dhcp
    ("D", "network <A.B.C.D> <A.B.C.D>"), ("D", "default-router <A.B.C.D>"), ("D", "dns-server <A.B.C.D>"), ("D", "domain-name <WORD>"),
    ("D", "lease <0-365> [<0-23>] [<0-59>]"), ("D", "lease infinite"),
    // ospf
    ("R", "network <A.B.C.D> <A.B.C.D> area <0-4294967295>"), ("R", "router-id <A.B.C.D>"), ("R", "passive-interface <IF>"),
    ("R", "passive-interface default"), ("R", "default-information originate"), ("R", "auto-cost reference-bandwidth <1-4294967>"), ("R", "log-adjacency-changes"),
    // acl
    ("AE", "{permit|deny} <LINE>"), ("AE", "<1-2147483647> {permit|deny} <LINE>"), ("AE", "<1-2147483647>"), ("AE", "remark <LINE>"),
    // common
    ("CISLVDRAE", "end"), ("CISLVDRAE", "exit"),
];

pub fn kw_help(w: &str) -> String {
    let h = match w {
        "enable" => "Turn on privileged commands", "exit" => "Exit from the EXEC", "logout" => "Exit from the EXEC", "disable" => "Turn off privileged commands",
        "configure" => "Enter configuration mode", "terminal" => "Configure from the terminal", "copy" => "Copy from one file to another",
        "write" => "Write running configuration to memory, network, or terminal", "erase" => "Erase a filesystem", "reload" => "Halt and perform a cold restart",
        "ping" => "Send echo messages", "traceroute" => "Trace route to destination", "telnet" => "Open a telnet connection", "ssh" => "Open a secure shell client connection",
        "show" => "Show running system information", "clear" => "Reset functions", "clock" => "Manage the system clock",
        "running-config" => "Current operating configuration", "startup-config" => "Contents of startup configuration", "version" => "System hardware and software status",
        "ip" => "Global IP configuration subcommands", "interface" => "Select an interface to configure", "interfaces" => "Interface status and configuration",
        "brief" => "Brief summary of IP status and configuration", "vlan" => "Vlan commands", "mac" => "MAC configuration", "mac-address-table" => "MAC forwarding table",
        "address-table" => "MAC forwarding table", "spanning-tree" => "Spanning Tree Subsystem", "route" => "Establish static routes", "arp" => "ARP table",
        "cdp" => "Global CDP configuration subcommands", "port-security" => "Show secure port information", "access-lists" => "List access lists",
        "hostname" => "Set system's network name", "secret" => "Assign the privileged level secret", "password" => "Assign the privileged level password",
        "service" => "Modify use of network based services", "password-encryption" => "Encrypt system passwords", "banner" => "Define a login banner",
        "motd" => "Set Message of the Day banner", "domain-name" => "Define the default domain name", "username" => "Establish User Name Authentication",
        "crypto" => "Encryption module", "line" => "Configure a terminal line", "console" => "Primary terminal line", "vty" => "Virtual terminal",
        "access-list" => "Add an access list entry", "router" => "Enable a routing process", "description" => "Interface specific description",
        "shutdown" => "Shutdown the selected interface", "address" => "Set the IP address of an interface", "switchport" => "Set switching mode characteristics",
        "mode" => "Set trunking mode of the interface", "access" => "Set access mode characteristics of the interface", "trunk" => "Set trunking characteristics of the interface",
        "native" => "Set trunking native characteristics when interface is in trunking mode", "allowed" => "Set allowed VLAN characteristics when interface is in trunking mode",
        "nonegotiate" => "Device will not engage in negotiation protocol on this interface", "portfast" => "Enable an interface to move directly to forwarding on link up",
        "bpduguard" => "Don't accept BPDUs on this interface", "encapsulation" => "Set encapsulation type for an interface", "login" => "Enable password checking",
        "transport" => "Define transport protocols for line", "input" => "Define which protocols to use when connecting to the terminal server",
        "exec-timeout" => "Set the EXEC timeout", "logging" => "Modify message logging facilities", "name" => "Ascii name of the VLAN",
        "network" => "Network number and mask", "default-router" => "Default routers", "dns-server" => "DNS servers", "no" => "Negate a command or set its defaults",
        "end" => "Exit from configure mode", "do" => "To run exec commands in config mode", "priority" => "Set the bridge priority for the spanning tree",
        "root" => "Configure switch as root", "primary" => "Configure this switch as primary root for this spanning tree",
        "secondary" => "Configure switch as secondary root", "rapid-pvst" => "Per-Vlan rapid spanning tree mode", "pvst" => "Per-Vlan spanning tree mode",
        "duplex" => "Configure duplex operation.", "speed" => "Configure speed operation.", "helper-address" => "Specify a destination address for UDP broadcasts",
        "access-group" => "Specify access control for packets", "nat" => "NAT configuration commands", "permit" => "Specify packets to forward", "deny" => "Specify packets to reject",
        "remark" => "Access list entry comment", "maximum" => "Max secure addresses", "violation" => "Security violation mode", "sticky" => "Configure dynamic secure addresses as sticky",
        "mac-address" => "Secure mac address", "routing" => "Enable IP routing", "default-gateway" => "Specify default gateway (if not routing IP)",
        "dhcp" => "Configure DHCP server and relay parameters", "pool" => "Configure DHCP address pools", "excluded-address" => "Prevent DHCP from assigning certain addresses",
        "ospf" => "Open Shortest Path First (OSPF)", "area" => "Configure OSPF area", "router-id" => "router-id for this OSPF process",
        "passive-interface" => "Suppress routing updates on an interface", "rsa" => "Generate RSA keys", "generate" => "Generate new keys", "key" => "Long term key operations",
        "modulus" => "Provide number of modulus bits on the command line", "general-keys" => "Generate a general purpose RSA key pair for signing and encryption",
        "connected" => "Show connected routes", "static" => "Show static routes", "mypubkey" => "Show public keys associated with my keys", "domain-lookup" => "Enable IP Domain Name System hostname translation", "vtp" => "Configure global VTP state", "dynamic" => "Set trunking mode to dynamically negotiate access or trunk mode",
        "auto" => "Set trunking mode dynamic negotiation parameter to AUTO", "desirable" => "Set trunking mode dynamic negotiation parameter to DESIRABLE",
        "summary" => "Summary of port states", "neighbors" => "CDP neighbor entries", "detail" => "Show detailed information", "dynamic-entries" => "",
        "status" => "Show interface line status", "trunk" | "users" => "Display information about terminal lines", "history" => "Display the session command history",
        _ => "",
    };
    h.to_string()
}

pub struct Ctx<'a> {
    pub sim: &'a mut Sim,
    pub s: &'a mut Session,
    pub out: &'a mut String,
    pub args: Vec<String>,
    pub neg: bool,
    pub line: String,
    pub skip: usize, // tokens before the command ("no", "do")
    pub plen: usize,
}
impl<'a> Ctx<'a> {
    pub fn d(&self) -> usize { self.s.dev }
    pub fn dev(&self) -> &Device { self.sim.dev(self.s.dev) }
    pub fn devm(&mut self) -> &mut Device { self.sim.devm(self.s.dev) }
    pub fn p(&mut self, s: &str) { self.out.push_str(s); }
    pub fn invalid(&mut self, tok: usize) {
        let toks = tokenize(&self.line);
        let off = toks.get(tok + self.skip).map(|x| x.1).unwrap_or(self.line.len());
        let caret = format!("{}^\n% Invalid input detected at '^' marker.\n\n", " ".repeat(self.plen + off));
        self.out.push_str(&caret);
    }
    pub fn incomplete(&mut self) { self.out.push_str("% Incomplete command.\n\n"); }
    pub fn a(&self, i: usize) -> &str { self.args.get(i).map(|s| s.as_str()).unwrap_or("") }
    pub fn ip(&self, i: usize) -> u32 { parse_ip(self.a(i)).unwrap_or(0) }
    pub fn n(&self, i: usize) -> u64 { self.a(i).parse().unwrap_or(0) }
    pub fn changed(&mut self) { self.devm().config_changed = true; }
}

pub fn exec_line(sim: &mut Sim, s: &mut Session, line: &str, out: &mut String) {
    let trimmed = line.trim();
    if trimmed.is_empty() { return; }
    let plen = prompt(sim, s).len();
    if s.mode.is_config() && (trimmed.starts_with('!') || trimmed == "Building configuration..." || trimmed.starts_with("Current configuration")) { return; }
    // output modifiers: show ... | include|exclude|begin|section <text>
    if let Some(bar) = line.find('|') {
        let left = line[..bar].trim_end();
        let lt = tokenize(left);
        let mut k = 0;
        if s.mode.is_config() && lt.first().map_or(false, |t| t.0.eq_ignore_ascii_case("do")) { k = 1; }
        let is_show = lt.get(k).map_or(false, |t| t.0.len() >= 2 && "show".starts_with(&t.0.to_ascii_lowercase()));
        if is_show && !left.is_empty() {
            let spec = line[bar + 1..].trim();
            let mut parts = spec.splitn(2, char::is_whitespace);
            let kind = parts.next().unwrap_or("").to_ascii_lowercase();
            let pat = parts.next().unwrap_or("").trim().to_string();
            let known = ["include", "exclude", "begin", "section"].iter().find(|w| !kind.is_empty() && w.starts_with(kind.as_str()));
            let Some(known) = known else {
                let off = line.len() - spec.len();
                out.push_str(&format!("{}^\n% Invalid input detected at '^' marker.\n\n", " ".repeat(plen + off)));
                return;
            };
            if pat.is_empty() { out.push_str("% Incomplete command.\n\n"); return; }
            let mut tmp = String::new();
            exec_line(sim, s, left, &mut tmp);
            if tmp.trim_start().starts_with('%') || tmp.trim_start().starts_with('^') { out.push_str(&tmp); return; }
            out.push_str(&filter_output(&tmp, known, &pat));
            return;
        }
    }
    let toks = tokenize(line);
    let first = toks[0].0.to_ascii_lowercase();
    // "do" in config modes
    if s.mode.is_config() && first == "do" {
        let rest = &line[toks.get(1).map(|x| x.1).unwrap_or(line.len())..];
        if rest.trim().is_empty() { out.push_str("% Incomplete command.\n\n"); return; }
        let saved = s.mode.clone();
        let mut tmp = s.clone();
        tmp.mode = Mode::Priv;
        run_line(sim, &mut tmp, line, rest, 'P', false, 1, plen, out);
        if matches!(tmp.mode, Mode::User) || tmp.closed { s.mode = saved; } // "do exit" etc: ignore
        if tmp.state != SState::Normal { s.state = tmp.state; }
        return;
    }
    if s.mode.is_config() && first == "no" {
        let rest = &line[toks.get(1).map(|x| x.1).unwrap_or(line.len())..];
        if rest.trim().is_empty() { out.push_str("% Incomplete command.\n\n"); return; }
        let mc = s.mode.key();
        run_line(sim, s, line, rest, mc, true, 1, plen, out);
        return;
    }
    let mc = s.mode.key();
    run_line(sim, s, line, line, mc, false, 0, plen, out);
}

// minimal regex (Kernighan-Pike: literals, ., *, ^, $) with | alternation and an optional (...) wrapper
fn re_here(re: &[char], t: &[char]) -> bool {
    if re.is_empty() { return true; }
    if re.len() >= 2 && re[1] == '*' { return re_star(re[0], &re[2..], t); }
    if re[0] == '$' && re.len() == 1 { return t.is_empty(); }
    if !t.is_empty() && (re[0] == '.' || re[0] == t[0]) { return re_here(&re[1..], &t[1..]); }
    false
}
fn re_star(c: char, re: &[char], t: &[char]) -> bool {
    let mut i = 0;
    loop {
        if re_here(re, &t[i..]) { return true; }
        if i < t.len() && (c == '.' || t[i] == c) { i += 1; } else { return false; }
    }
}
fn re_search(re: &str, text: &str) -> bool {
    let re: Vec<char> = re.chars().collect(); let t: Vec<char> = text.chars().collect();
    if re.first() == Some(&'^') { return re_here(&re[1..], &t); }
    (0..=t.len()).any(|i| re_here(&re, &t[i..]))
}
fn pipe_match(line: &str, pat: &str) -> bool {
    let p = pat.trim();
    let p = p.strip_prefix('(').and_then(|x| x.strip_suffix(')')).unwrap_or(p);
    p.split('|').any(|alt| re_search(alt, line))
}
fn filter_output(text: &str, kind: &str, pat: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut o = String::new();
    match kind {
        "include" => for l in &lines { if pipe_match(l, pat) { o.push_str(l); o.push('\n'); } },
        "exclude" => for l in &lines { if !pipe_match(l, pat) { o.push_str(l); o.push('\n'); } },
        "begin" => { let mut on = false; for l in &lines { if !on && pipe_match(l, pat) { on = true; } if on { o.push_str(l); o.push('\n'); } } }
        _ => {
            let mut i = 0;
            while i < lines.len() {
                let mut j = i + 1;
                while j < lines.len() && (lines[j].starts_with(' ') ) { j += 1; }
                if pipe_match(lines[i], pat) { for l in &lines[i..j] { o.push_str(l); o.push('\n'); } }
                else {
                    let hits: Vec<&&str> = lines[i + 1..j].iter().filter(|l| pipe_match(l, pat)).collect();
                    if !hits.is_empty() { o.push_str(lines[i]); o.push('\n'); for l in hits { o.push_str(l); o.push('\n'); } }
                }
                i = j;
            }
        }
    }
    o
}

fn run_line(sim: &mut Sim, s: &mut Session, full: &str, cmd: &str, mc: char, neg: bool, skip: usize, plen: usize, out: &mut String) {
    let mut m = match_line(mc, cmd);
    if matches!(m, Match::Invalid(_) | Match::Ambiguous(_)) && matches!(mc, 'I' | 'S' | 'L' | 'V' | 'D' | 'R' | 'A' | 'E') {
        // fall back to global config; on success IOS drops back to (config)
        if let Match::Cmd { pat, args, kws } = match_line('C', cmd) {
            if pat != "exit" && pat != "end" { s.mode = Mode::Config; m = Match::Cmd { pat, args, kws }; }
        }
    }
    let toks_full = tokenize(full);
    let cmd_off = full.len() - cmd.len();
    match m {
        Match::Cmd { pat, args, .. } => {
            let mut c = Ctx { sim, s, out, args, neg, line: full.to_string(), skip, plen };
            run(&mut c, &pat);
        }
        Match::Incomplete => out.push_str("% Incomplete command.\n\n"),
        Match::Ambiguous(w) => out.push_str(&format!("% Ambiguous command: \"{}\"\n", if skip > 0 { format!("{} {}", toks_full[0].0, w) } else { w })),
        Match::Invalid(off) => {
            let abs = cmd_off + off;
            if matches!(mc, 'U' | 'P') && off == 0 && tokenize(cmd).len() == 1 && !neg {
                let w = tokenize(cmd)[0].0.clone();
                if sim.dev(s.dev).cfg.domain_lookup { out.push_str(&format!("Translating \"{}\"...domain server (255.255.255.255)\n", w)); }
                out.push_str("% Unknown command or computer name, or unable to find computer address\n");
            } else {
                out.push_str(&format!("{}^\n% Invalid input detected at '^' marker.\n\n", " ".repeat(plen + abs)));
            }
        }
    }
}

fn need(c: &mut Ctx, n: usize) -> bool { if c.args.len() < n && !c.neg { c.incomplete(); false } else { true } }

// ---------------- helpers used by handlers ----------------
fn cur_refs(c: &Ctx) -> Vec<IfRef> { if let Mode::If { refs, .. } = &c.s.mode { refs.clone() } else { vec![] } }
fn cur_ports(c: &Ctx) -> Vec<usize> { cur_refs(c).into_iter().filter_map(|r| if let IfRef::Port(p) = r { Some(p) } else { None }).collect() }
fn is_switchport_ctx(c: &Ctx) -> bool {
    let refs = cur_refs(c);
    !refs.is_empty() && refs.iter().all(|r| matches!(r, IfRef::Port(p) if c.dev().ports[*p].switchport))
}
fn require_switchport(c: &mut Ctx, tok: usize) -> bool { if is_switchport_ctx(c) { true } else { c.invalid(tok); false } }

pub fn log_if_changed(sim: &mut Sim, d: usize) { sim.links_changed(&[d]); }

// Packet Tracer rejects some show commands per device type; returns the offending token.
fn show_rejected(kind: Kind, pat: &str) -> Option<usize> {
    let ip_sub = |p: &str| p.starts_with("show ip route") || p.starts_with("show ip ospf") || p == "show ip protocols" || p == "show ip nat translations";
    match kind {
        Kind::Router if pat.starts_with("show port-security") || pat == "show interfaces status" || pat == "show dtp"
            || pat.starts_with("show mac") || pat == "show errdisable recovery" => Some(1),
        Kind::Switch if pat == "show errdisable recovery" => Some(1),
        Kind::Switch if ip_sub(pat) => Some(2),
        _ => None,
    }
}

pub fn run(c: &mut Ctx, pat: &str) {
    let d = c.d();
    let neg = c.neg;
    match pat {
        // ---------------- exec ----------------
        "enable" => {
            let dev = c.dev();
            if dev.cfg.enable_secret.is_none() && dev.cfg.enable_password.is_none() {
                if c.s.vty { c.p("% No password set.\n"); } else { c.s.mode = Mode::Priv; }
            } else { c.s.state = SState::EnablePass { tries: 0 }; }
        }
        "disable" => c.s.mode = Mode::User,
        "exit" | "logout" if matches!(c.s.mode, Mode::User | Mode::Priv) => {
            if c.s.vty { c.s.closed = true; }
            else {
                c.s.mode = Mode::User;
                c.s.state = SState::PressReturn;
                let h = c.dev().name().to_string();
                c.p(&format!("\n\n\n\n{} con0 is now available\n\n\n\n\n\nPress RETURN to get started.\n\n\n", h));
            }
        }
        "exit" => {
            c.s.mode = match &c.s.mode { Mode::Config => Mode::Priv, _ => Mode::Config };
        }
        "end" => {
            c.s.mode = Mode::Priv;
            let who = if c.s.vty { format!("{} on vty0 ({})", c.s.user.clone().unwrap_or_else(|| "console".into()), ip_str(c.s.from_ip)) } else { "console".into() };
            let msg = format!("%SYS-5-CONFIG_I: Configured from console by {}", who);
            c.sim.consoles[d].log(&msg);
            if c.s.vty { c.p(""); }
        }
        "configure terminal" => { c.p("Enter configuration commands, one per line.  End with CNTL/Z.\n"); c.s.mode = Mode::Config; }
        "copy running-config startup-config" => c.s.state = SState::Filename { action: "copy-rs-start".into() },
        "copy startup-config running-config" => c.s.state = SState::Filename { action: "copy-rs".into() },
        "write" | "write memory" => { c.p("Building configuration...\n[OK]\n"); save_startup(c.sim, d); }
        "write erase" | "erase startup-config" | "erase nvram:" => c.s.state = SState::Confirm { action: "erase".into() },
        "reload" => {
            let unsaved = c.dev().config_changed;
            c.s.state = if unsaved { SState::SaveQuestion } else { SState::Confirm { action: "reload".into() } };
        }
        "ping" => c.p("% Incomplete command.\n\n"),
        p if p.starts_with("ping <A.B.C.D>") => {
            let dst = c.ip(0);
            let mut count = 5; let mut size = 100; let mut src = None;
            if p.contains("repeat") { count = c.n(1) as u32; }
            if p.contains("size") { size = c.n(1) as u32; }
            if p.contains("source <A.B.C.D>") { src = Some(c.ip(1)); }
            if p.contains("source <IF>") {
                let dev = c.dev();
                match l3::find_l3_by_name(dev, c.a(1)).and_then(|r| dev.l3(r)).and_then(|l| l.ip) { Some((a, _)) => src = Some(a), None => { c.p("% Invalid source interface - IP not enabled or interface is down\n"); return; } }
            }
            crate::jobs::start_ping(c.sim, owner_of(c), d, dst, count, size, 2, src, Style::Ios, false);
        }
        "traceroute <A.B.C.D>" => { let dst = c.ip(0); crate::jobs::start_trace(c.sim, owner_of(c), d, dst, Style::Ios); }
        "telnet <A.B.C.D>" => { let dst = c.ip(0); crate::jobs::start_connect(c.sim, owner_of(c), d, "telnet", dst, None); }
        "ssh -l <WORD> <A.B.C.D>" => { let u = c.a(0).to_string(); let dst = c.ip(1); crate::jobs::start_connect(c.sim, owner_of(c), d, "ssh", dst, Some(u)); }
        "clear mac address-table dynamic" | "clear mac-address-table dynamic" => c.devm().mac_table.retain(|e| e.stat || e.sticky),
        "clear arp-cache" => c.devm().arp.clear(),
        "clear ip nat translation *" => c.devm().nat_table.clear(),
        "clear ip ospf process" => { c.p("Reset ALL OSPF processes? [no]: \n"); }
        "clear counters" => { c.p("Clear \"show interface\" counters on all interfaces [confirm]\n"); for p in c.devm().ports.iter_mut() { p.rx_pkts = 0; p.tx_pkts = 0; } }
        "terminal length <0-512>" | "terminal monitor" | "clock set <LINE>" => {}
        p if p.starts_with("show ") => {
            if let Some(t) = show_rejected(c.dev().kind, p) { c.invalid(t); return; }
            let o = crate::show::show(c.sim, d, p, &c.args, c.s); c.p(&o);
        }

        // ---------------- global config ----------------
        "hostname <WORD>" | "hostname" => {
            let n = if neg { c.dev().kind.default_prefix().replace("Multilayer ", "").to_string() } else { c.a(0).to_string() };
            if !need(c, 1) { return; }
            if n.chars().next().map_or(false, |ch| !ch.is_ascii_alphabetic()) && !neg { c.p("% Hostname contains one or more illegal characters.\n"); return; }
            c.devm().cfg.hostname = n; c.changed();
        }
        "enable secret <LINE>" | "enable secret" => {
            if neg { c.devm().cfg.enable_secret = None; c.changed(); return; }
            if !need(c, 1) { return; }
            let v = strip_type(c.a(0));
            if c.dev().cfg.enable_password.as_deref() == Some(v.as_str()) {
                c.p("The enable secret you have chosen is the same as your enable password.\nThis is not recommended.  Re-enter the enable secret.\n\n");
            }
            c.devm().cfg.enable_secret = Some(v); c.changed();
        }
        "enable password <LINE>" | "enable password" => {
            if neg { c.devm().cfg.enable_password = None; c.changed(); return; }
            if !need(c, 1) { return; }
            let v = strip_type(c.a(0));
            if c.dev().cfg.enable_secret.as_deref() == Some(v.as_str()) {
                c.p("The enable password you have chosen is the same as your enable secret.\nThis is not recommended.  Re-enter the enable password.\n\n");
            }
            c.devm().cfg.enable_password = Some(v); c.changed();
        }
        "service password-encryption" => { let n = neg; c.devm().cfg.pw_encryption = !n; c.changed(); }
        "service timestamps <LINE>" | "version <WORD>" | "ip cef" | "ipv6 cef" | "license <LINE>" | "ip classless" | "ip flow-export <LINE>"
            | "logging <LINE>" | "clock timezone <LINE>" | "boot-start-marker" | "boot-end-marker" | "spanning-tree extend system-id" | "mdix auto"
            | "log-adjacency-changes" | "ip http secure-server" => {}
        "ip http server" => { let n = neg; c.devm().cfg.http_server = !n; }
        "banner motd <LINE>" | "banner motd" | "banner login <LINE>" | "banner login" => {
            let kind = if pat.contains("motd") { "motd" } else { "login" };
            if neg { set_banner_opt(c.sim, d, kind, None); c.changed(); return; }
            if !need(c, 1) { return; }
            let text = c.a(0).to_string();
            let delim = text.chars().next().unwrap();
            let rest = &text[delim.len_utf8()..];
            if let Some(i) = rest.find(delim) { set_banner(c.sim, d, kind, &rest[..i]); }
            else {
                c.p(&format!("Enter TEXT message.  End with the character '{}'.\n", delim));
                let mut t = rest.to_string(); if !t.is_empty() { t.push('\n'); }
                c.s.state = SState::Banner { kind: kind.into(), delim, text: t };
            }
            c.changed();
        }
        "ip domain-name <WORD>" | "ip domain name <WORD>" | "ip domain-name" => {
            if neg { c.devm().cfg.domain = None; return; }
            if !need(c, 1) { return; }
            let v = c.a(0).to_string(); c.devm().cfg.domain = Some(v); c.changed();
        }
        "ip domain-lookup" | "ip domain lookup" => { let n = neg; c.devm().cfg.domain_lookup = !n; c.changed(); }
        "ip name-server <A.B.C.D>" => { let ip = c.ip(0); if neg { c.devm().cfg.name_servers.retain(|x| *x != ip); } else { c.devm().cfg.name_servers.push(ip); } }
        "ip routing" => {
            if c.dev().kind == Kind::Switch { c.invalid(1); return; }
            let n = neg; c.devm().cfg.ip_routing = !n; c.changed();
        }
        "ip default-gateway <A.B.C.D>" | "ip default-gateway" => {
            if neg { c.devm().cfg.default_gateway = None; return; }
            if !need(c, 1) { return; }
            let ip = c.ip(0); c.devm().cfg.default_gateway = Some(ip); c.changed();
        }
        p if p.starts_with("ip route ") => {
            if c.dev().kind == Kind::Switch { c.invalid(1); return; }
            let net = c.ip(0); let mask = c.ip(1);
            if mask_len(mask).is_none() { c.p("%Inconsistent address and mask\n"); return; }
            if net & !mask != 0 { c.p("%Inconsistent address and mask\n"); return; }
            let mut r = StaticRoute { net, mask, nh: None, iface: None, ad: 1, permanent: p.ends_with("permanent") };
            let mut i = 2;
            if p.contains("<IF>") {
                let dev = c.dev();
                match l3::find_l3_by_name(dev, c.a(2)) { Some(rf) => r.iface = Some(dev.if_name(rf)), None => { c.invalid(4); return; } }
                i = 3;
                if p.contains("<IF> <A.B.C.D>") || (p.contains("[<A.B.C.D>]") && c.args.get(3).map_or(false, |a| parse_ip(a).is_some())) {
                    if let Some(a) = c.args.get(3).and_then(|a| parse_ip(a)) { r.nh = Some(a); i = 4; }
                }
            } else { r.nh = Some(c.ip(2)); i = 3; }
            if let Some(a) = c.args.get(i).and_then(|a| a.parse::<u8>().ok()) { r.ad = a; }
            let dm = c.devm();
            if neg {
                dm.cfg.routes.retain(|x| !(x.net == r.net && x.mask == r.mask && (r.nh.is_none() || x.nh == r.nh) && (r.iface.is_none() || x.iface == r.iface)));
            } else {
                dm.cfg.routes.retain(|x| !(x.net == r.net && x.mask == r.mask && x.nh == r.nh && x.iface == r.iface));
                dm.cfg.routes.push(r);
            }
            c.changed();
        }
        "username <WORD> <LINE>" | "username <WORD>" => {
            let name = c.a(0).to_string();
            if neg { c.devm().cfg.users.retain(|u| u.name != name); c.changed(); return; }
            if c.args.len() < 2 { c.devm().cfg.users.retain(|u| u.name != name); c.devm().cfg.users.push(User { name, privilege: None, secret: false, pw: String::new() }); return; }
            let rest = c.a(1).to_string();
            let t: Vec<&str> = rest.split_whitespace().collect();
            let mut i = 0; let mut privilege = None; let mut secret = false; let mut pw = None;
            while i < t.len() {
                match t[i].to_ascii_lowercase().as_str() {
                    x if "privilege".starts_with(x) && x.len() >= 2 => { privilege = t.get(i + 1).and_then(|v| v.parse().ok()); if privilege.is_none() { c.invalid(3 + i); return; } i += 2; }
                    x if "password".starts_with(x) && x.len() >= 2 => { pw = Some(rest_after(&rest, i + 1)); break; }
                    x if "secret".starts_with(x) && x.len() >= 2 => { secret = true; pw = Some(rest_after(&rest, i + 1)); break; }
                    _ => { c.invalid(2 + i); return; }
                }
            }
            let Some(pw) = pw else { c.incomplete(); return };
            let pw = strip_type(&pw);
            if pw.is_empty() { c.incomplete(); return; }
            let dm = c.devm();
            dm.cfg.users.retain(|u| u.name != name);
            dm.cfg.users.push(User { name, privilege, secret, pw });
            c.changed();
        }
        "crypto key generate rsa" | "crypto key generate rsa general-keys" | "crypto key generate rsa modulus <360-4096>" | "crypto key generate rsa general-keys modulus <360-4096>" => {
            let dev = c.dev();
            if dev.cfg.hostname == dev.kind.default_prefix() || dev.cfg.hostname == "Switch" || dev.cfg.hostname == "Router" { c.p(&format!("% Please define a hostname other than {}.\n", dev.cfg.hostname)); return; }
            if dev.cfg.domain.is_none() { c.p("% Please define a domain-name first.\n"); return; }
            let dn = format!("{}.{}", dev.cfg.hostname, dev.cfg.domain.clone().unwrap());
            c.p(&format!("The name for the keys will be: {}\n", dn));
            if pat.contains("modulus") { let b = c.n(0) as u32; gen_rsa(c.sim, d, b, c.out); }
            else {
                c.p("Choose the size of the key modulus in the range of 360 to 4096 for your\n  General Purpose Keys. Choosing a key modulus greater than 512 may take\n  a few minutes.\n\n");
                c.s.state = SState::Modulus;
            }
        }
        "crypto key zeroize rsa" => {
            if c.dev().cfg.rsa_bits.is_none() { c.p("% No Signature RSA Keys found in configuration.\n"); return; }
            c.devm().cfg.rsa_bits = None;
            c.sim.consoles[d].log("%SSH-5-DISABLED: SSH 1.99 has been disabled");
        }
        "ip ssh version 1" | "ip ssh version 2" | "ip ssh version" => {
            if neg { c.devm().cfg.ssh_version = None; return; }
            if !need(c, 0) { return; }
            let v = if pat.ends_with('2') { 2 } else { 1 };
            if v == 2 && c.dev().cfg.rsa_bits.map_or(true, |b| b < 768) { c.p("Please create RSA keys (of atleast 768 bits size) to enable SSH v2.\n"); return; }
            c.devm().cfg.ssh_version = Some(v); c.changed();
        }
        "ip ssh time-out <1-120>" => { let v = c.n(0) as u32; c.devm().cfg.ssh_timeout = if neg { None } else { Some(v) }; }
        "ip ssh authentication-retries <0-5>" => { let v = c.n(0) as u32; c.devm().cfg.ssh_retries = if neg { None } else { Some(v) }; }
        "interface <IF>" => enter_interface(c),
        "interface range <RANGE>" => {
            let spec = c.a(0).to_string();
            match parse_range(c.dev(), &spec) { Some(v) => c.s.mode = Mode::If { refs: v.into_iter().map(IfRef::Port).collect(), range: true }, None => c.invalid(2) }
        }
        "line console <0-0>" => c.s.mode = Mode::Line { kind: "con".into(), lo: 0, hi: 0 },
        "line aux <0-0>" => c.s.mode = Mode::Line { kind: "aux".into(), lo: 0, hi: 0 },
        p if p.starts_with("line vty") => {
            let lo = c.n(0) as usize;
            let hi = if c.args.len() > 1 { c.n(1) as usize } else { lo };
            let max = if c.dev().kind.is_switch() { 15 } else { 15 };
            if hi < lo || hi > max { c.p("%Invalid line range\n"); return; }
            if hi > 4 && c.dev().cfg.vty_count < 16 { c.devm().cfg.vty_count = 16; }
            c.s.mode = Mode::Line { kind: "vty".into(), lo, hi };
        }
        "vlan <VLIST>" => {
            if !c.dev().kind.is_switch() { c.invalid(0); return; }
            let ids: Vec<u16> = parse_list(c.a(0), 1, 4094).unwrap().into_iter().map(|x| x as u16).collect();
            if neg {
                for v in ids {
                    if v == 1 { c.p("Default VLAN 1 may not be deleted.\n"); continue; }
                    if (1002..=1005).contains(&v) { c.p(&format!("Default VLAN {} may not be deleted.\n", v)); continue; }
                    c.devm().cfg.vlans.remove(&v);
                }
                c.changed();
                relink(c.sim, d);
                return;
            }
            for &v in &ids {
                if (1002..=1005).contains(&v) { c.p(&format!("Default VLAN {} may not be modified.\n", v)); return; }
                if v > 1005 && c.dev().cfg.vtp_mode != "transparent" { /* IOS 15 allows extended range in VTPv3/transparent; PT accepts */ }
                c.devm().cfg.vlans.entry(v).or_insert_with(|| format!("VLAN{:04}", v));
            }
            c.s.mode = Mode::Vlan(ids);
            c.changed();
            relink(c.sim, d);
        }
        "spanning-tree mode pvst" | "spanning-tree mode rapid-pvst" => {
            if !c.dev().kind.is_switch() { c.invalid(0); return; }
            let m = if pat.ends_with("rapid-pvst") && !neg { StpMode::Rapid } else { StpMode::Pvst };
            c.devm().cfg.stp_mode = m;
            c.devm().stp.clear();
            c.changed();
            relink(c.sim, d);
        }
        "spanning-tree vlan <VLIST> priority <0-61440>" | "spanning-tree vlan <VLIST> priority" | "spanning-tree vlan <VLIST>" => {
            if !c.dev().kind.is_switch() { c.invalid(0); return; }
            let ids: Vec<u16> = parse_list(c.a(0), 1, 4094).unwrap().into_iter().map(|x| x as u16).collect();
            if neg { for v in &ids { c.devm().cfg.stp_prio.remove(v); c.devm().cfg.stp_root.remove(v); } restp(c.sim, d); return; }
            if c.args.len() < 2 { c.incomplete(); return; }
            let pr = c.n(1);
            if pr % 4096 != 0 {
                c.p("% Bridge Priority must be in increments of 4096.\n% Allowed values are: \n  0     4096  8192  12288 16384 20480 24576 28672\n  32768 36864 40960 45056 49152 53248 57344 61440\n");
                return;
            }
            for v in ids { c.devm().cfg.stp_prio.insert(v, pr as u16); c.devm().cfg.stp_root.remove(&v); }
            c.changed();
            restp(c.sim, d);
        }
        "spanning-tree vlan <VLIST> root primary" | "spanning-tree vlan <VLIST> root secondary" => {
            if !c.dev().kind.is_switch() { c.invalid(0); return; }
            let ids: Vec<u16> = parse_list(c.a(0), 1, 4094).unwrap().into_iter().map(|x| x as u16).collect();
            for v in ids {
                if neg { c.devm().cfg.stp_prio.remove(&v); continue; }
                let pr = if pat.ends_with("primary") {
                    let cur_root = c.dev().stp.get(&v).map(|i| i.root.0.saturating_sub(v)).unwrap_or(32768);
                    if cur_root > 24576 { 24576 } else { cur_root.saturating_sub(4096) }
                } else { 28672 };
                c.devm().cfg.stp_prio.insert(v, pr);
            }
            c.changed();
            restp(c.sim, d);
        }
        "spanning-tree portfast default" => {
            let n = neg; c.devm().cfg.portfast_default = !n;
            if !n { c.p("%Warning: this command enables portfast by default on all interfaces. You\n should now disable portfast explicitly on switched ports leading to hubs,\n switches and bridges as they may create temporary bridging loops.\n"); }
            c.changed();
        }
        "spanning-tree portfast bpduguard default" => { let n = neg; c.devm().cfg.bpduguard_default = !n; c.changed(); }
        "vtp mode server" | "vtp mode client" | "vtp mode transparent" => {
            let m = pat.rsplit(' ').next().unwrap().to_string();
            c.p(&format!("Setting device to VTP {} mode.\n", m.to_uppercase()));
            c.devm().cfg.vtp_mode = m;
        }
        "vtp domain <WORD>" => { let v = c.a(0).to_string(); c.p(&format!("Changing VTP domain name from NULL to {}\n", v)); c.devm().cfg.vtp_domain = Some(v); }
        "vtp password <WORD>" => { let v = c.a(0).to_string(); c.p(&format!("Setting device VLAN database password to {}\n", v)); c.devm().cfg.vtp_password = Some(v); }
        "ip dhcp pool <WORD>" => {
            let n = c.a(0).to_string();
            if neg { c.devm().cfg.dhcp_pools.retain(|p| p.name != n); return; }
            if !c.dev().cfg.dhcp_pools.iter().any(|p| p.name == n) { c.devm().cfg.dhcp_pools.push(DhcpPool { name: n.clone(), network: None, router: None, dns: None, domain: None, lease_days: 1 }); }
            c.s.mode = Mode::Dhcp(n); c.changed();
        }
        "ip dhcp excluded-address <A.B.C.D>" | "ip dhcp excluded-address <A.B.C.D> <A.B.C.D>" => {
            let a = c.ip(0); let b = if c.args.len() > 1 { c.ip(1) } else { a };
            if neg { c.devm().cfg.dhcp_excluded.retain(|x| *x != (a, b)); } else { c.devm().cfg.dhcp_excluded.push((a, b)); }
            c.changed();
        }
        "access-list <1-2699> <LINE>" | "access-list <1-2699>" => {
            let num = c.a(0).to_string();
            let n: u32 = num.parse().unwrap_or(0);
            if neg { c.devm().cfg.acls.remove(&num); c.changed(); return; }
            if c.args.len() < 2 { c.incomplete(); return; }
            let ext = (100..=199).contains(&n) || (2000..=2699).contains(&n);
            if n > 99 && !ext && !(1300..=1999).contains(&n) { c.invalid(1); return; }
            let text = c.a(1).to_string();
            let is_remark = text.split_whitespace().next().map_or(false, |w| w.eq_ignore_ascii_case("remark"));
            let parsed = if is_remark {
                let body = text.trim_start()[6..].trim().to_string();
                if body.is_empty() { c.incomplete(); return; }
                Ok(AclEntry { seq: 0, permit: true, proto: AclProto::Ip, src: (0, 0), sport: PortMatch::Any, dst: (0, 0), dport: PortMatch::Any, extended: ext, established: false, icmp_type: None, log: false, remark: Some(body), hits: 0 })
            } else { parse_acl_entry(&text, ext) };
            match parsed {
                Ok(mut e) => {
                    let dm = c.devm();
                    let acl = dm.cfg.acls.entry(num.clone()).or_insert(Acl { name: num, extended: ext, named: false, entries: vec![] });
                    e.seq = acl.entries.iter().filter(|x| x.remark.is_none()).map(|x| x.seq).max().unwrap_or(0) + 10;
                    acl.entries.push(e);
                    c.changed();
                }
                Err(i) => c.invalid(2 + i),
            }
        }
        "ip access-list standard <WORD>" | "ip access-list extended <WORD>" => {
            let name = c.a(0).to_string();
            let ext = pat.contains("extended");
            if neg { c.devm().cfg.acls.remove(&name); return; }
            if let Some(a) = c.dev().cfg.acls.get(&name) { if a.extended != ext { c.p(&format!("% A named {} IP access list with this name already exists\n", if a.extended { "extended" } else { "standard" })); return; } }
            let named = name.parse::<u32>().is_err();
            c.devm().cfg.acls.entry(name.clone()).or_insert(Acl { name: name.clone(), extended: ext, named, entries: vec![] });
            c.s.mode = Mode::Acl { name, ext };
        }
        "router ospf <1-65535>" => {
            if c.dev().kind == Kind::Switch { c.invalid(0); return; }
            let pid = c.n(0) as u32;
            if neg { c.devm().cfg.ospf.retain(|o| o.pid != pid); crate::ospf::ospf_recompute_all(c.sim); return; }
            if !c.dev().cfg.ospf.iter().any(|o| o.pid == pid) { c.devm().cfg.ospf.push(Ospf { pid, router_id: None, networks: vec![], passive: vec![], passive_default: false, default_originate: false, auto_cost_ref: None }); }
            c.s.mode = Mode::Router(pid); c.changed();
        }
        p if p.starts_with("ip nat inside source list") => {
            let acl = c.a(0).to_string();
            let mut r = NatRule { acl, pool: None, iface: None, overload: p.ends_with("overload") };
            if p.contains("interface") {
                let dev = c.dev();
                match l3::find_l3_by_name(dev, c.a(1)) { Some(rf) => r.iface = Some(dev.if_name(rf)), None => { c.invalid(5); return; } }
                r.overload = true;
            } else { r.pool = Some(c.a(1).to_string()); }
            let dm = c.devm();
            dm.cfg.nat_rules.retain(|x| x.acl != r.acl);
            if !neg { c.devm().cfg.nat_rules.push(r); }
            c.changed();
        }
        "ip nat inside source static <A.B.C.D> <A.B.C.D>" => {
            let (l, g) = (c.ip(0), c.ip(1));
            c.devm().cfg.nat_static.retain(|x| x.local != l);
            if !neg { c.devm().cfg.nat_static.push(NatStatic { local: l, global: g }); }
            c.changed();
        }
        "ip nat pool <WORD> <A.B.C.D> <A.B.C.D> netmask <A.B.C.D>" => {
            let p = NatPool { name: c.a(0).to_string(), start: c.ip(1), end: c.ip(2), mask: c.ip(3) };
            c.devm().cfg.nat_pools.retain(|x| x.name != p.name);
            if !neg { c.devm().cfg.nat_pools.push(p); }
            c.changed();
        }
        "ip redirects" | "ip unreachables" | "ip proxy-arp" | "ip directed-broadcast" | "clock rate <1200-8000000>" => {
            let default_on = pat != "ip directed-broadcast" && !pat.starts_with("clock");
            let line = if pat.starts_with("clock") { format!("clock rate {}", c.a(0)) } else { pat.to_string() };
            let off = format!("no {}", pat);
            for r in cur_refs(c) {
                if let Some(l) = c.devm().l3_mut(r) {
                    l.extra.retain(|x| *x != line && *x != off && !(pat.starts_with("clock") && x.starts_with("clock rate")));
                    if default_on && neg { l.extra.push(off.clone()); }
                    if !default_on && !neg { l.extra.push(line.clone()); }
                }
            }
            c.changed();
        }
        "errdisable recovery cause <WORD>" => {
            if !c.dev().kind.is_switch() { c.invalid(0); return; }
            let w = c.a(0).to_ascii_lowercase();
            const CAUSES: [&str; 22] = ["all", "arp-inspection", "bpduguard", "channel-misconfig", "dhcp-rate-limit", "dtp-flap", "gbic-invalid", "inline-power", "l2ptguard", "link-flap", "mac-limit", "loopback", "pagp-flap", "port-mode-failure", "pppoe-ia-rate-limit", "psecure-violation", "security-violation", "sfp-config-mismatch", "storm-control", "udld", "unicast-flood", "vmps"];
            let Some(cause) = CAUSES.iter().find(|x| **x == w) else { c.invalid(3); return };
            let cause = cause.to_string();
            let dm = c.devm();
            dm.cfg.errdisable_causes.retain(|x| *x != cause);
            if !neg { dm.cfg.errdisable_causes.push(cause); }
            c.changed();
        }
        "errdisable recovery interval <30-86400>" => {
            if !c.dev().kind.is_switch() { c.invalid(0); return; }
            let v = c.n(0) as u32;
            c.devm().cfg.errdisable_interval = if neg { None } else { Some(v) };
            c.changed();
        }
        "cdp run" => { let n = neg; c.devm().cfg.cdp_run = !n; }
        "login block-for <1-65535> attempts <1-65535> within <1-65535>" => { let v = (c.n(0) as u32, c.n(1) as u32, c.n(2) as u32); c.devm().cfg.login_block = if neg { None } else { Some(v) }; }
        "security passwords min-length <0-16>" => { let v = c.n(0) as u32; c.devm().cfg.min_pw_len = if neg { None } else { Some(v) }; }
        "mac address-table static <H.H.H> vlan <1-4094> interface <IF>" => {
            let mac = parse_mac(c.a(0)).unwrap(); let vlan = c.n(1) as u16;
            let Some(p) = c.dev().find_port(c.a(2)) else { c.invalid(6); return };
            let now = c.sim.now;
            let dm = c.devm();
            dm.mac_table.retain(|e| !(e.mac == mac && e.vlan == vlan));
            if !neg { c.devm().mac_table.push(MacEntry { vlan, mac, port: p, stat: true, sticky: false, t: now }); }
        }

        // ---------------- interface ----------------
        "description <LINE>" | "description" => {
            let v = if neg { String::new() } else { c.a(0).to_string() };
            for r in cur_refs(c) {
                if let IfRef::Port(p) = r { c.devm().ports[p].desc = v.clone(); }
                if let Some(l) = c.devm().l3_mut(r) { l.desc = v.clone(); }
            }
            c.changed();
        }
        "shutdown" => {
            let shut = !neg;
            for r in cur_refs(c) {
                match r {
                    IfRef::Port(p) => {
                        let was = c.dev().ports[p].shutdown;
                        let errd = c.dev().ports[p].err_disabled.is_some();
                        if shut && errd { c.devm().ports[p].err_disabled = None; c.devm().ports[p].psec.learned.clear(); }
                        c.devm().ports[p].shutdown = shut;
                        if was == shut && !(shut && errd) { continue; }
                        let before = c.dev().ports[p].link_up;
                        c.sim.admin_hint = Some((d, p));
                        c.sim.port_admin_changed(d, p);
                        c.sim.admin_hint = None;
                        let after = c.dev().ports[p].link_up;
                        let name = c.dev().ports[p].name.clone();
                        if before == after && !(shut && errd) {
                            if shut { c.sim.log(d, &format!("%LINK-5-CHANGED: Interface {}, changed state to administratively down", name)); }
                            else { c.sim.log(d, &format!("%LINK-3-UPDOWN: Interface {}, changed state to down", name)); }
                        } else if shut && errd && before == after {
                            c.sim.log(d, &format!("%LINK-5-CHANGED: Interface {}, changed state to administratively down", name));
                        }
                    }
                    IfRef::Svi(v) => {
                        let was = c.dev().svis.iter().find(|s| s.vlan == v).map(|s| s.l3.shutdown).unwrap_or(false);
                        if let Some(s) = c.devm().svis.iter_mut().find(|s| s.vlan == v) { s.l3.shutdown = shut; }
                        if was != shut {
                            c.sim.log(d, &format!("%LINK-5-CHANGED: Interface Vlan{}, changed state to {}", v, if shut { "administratively down" } else { "up" }));
                            c.sim.svi_sync(d);
                        }
                    }
                    other => {
                        let name = c.dev().if_name(other);
                        let was = c.dev().l3(other).map(|l| l.shutdown).unwrap_or(false);
                        if let Some(l) = c.devm().l3_mut(other) { l.shutdown = shut; }
                        if was != shut {
                            c.sim.log(d, &format!("%LINK-5-CHANGED: Interface {}, changed state to {}", name, if shut { "administratively down" } else { "up" }));
                            if matches!(other, IfRef::Loop(_)) || c.dev().l3_up(other) || shut {
                                c.sim.log(d, &format!("%LINEPROTO-5-UPDOWN: Line protocol on Interface {}, changed state to {}", name, if shut { "down" } else { "up" }));
                            }
                        }
                    }
                }
            }
            c.changed();
            crate::ospf::ospf_recompute_all(c.sim);
        }
        "ip address <A.B.C.D> <A.B.C.D>" | "ip address <A.B.C.D> <A.B.C.D> secondary" | "ip address" | "ip address dhcp" => {
            let refs = cur_refs(c);
            if refs.iter().any(|r| matches!(r, IfRef::Port(p) if c.dev().ports[*p].switchport)) { c.invalid(1); return; }
            if neg || pat == "ip address" {
                if !neg { c.incomplete(); return; }
                for r in &refs { if let Some(l) = c.devm().l3_mut(*r) { l.ip = None; l.secondary.clear(); l.dhcp = false; } }
                c.changed(); crate::ospf::ospf_recompute_all(c.sim); return;
            }
            if pat.ends_with("dhcp") { for r in &refs { if let Some(l) = c.devm().l3_mut(*r) { l.dhcp = true; } } return; }
            let (ip, mask) = (c.ip(0), c.ip(1));
            if mask_len(mask).is_none() { c.p(&format!("Bad mask 0x{:X} for address {}\n", mask, ip_str(ip))); return; }
            if mask != u32::MAX && mask != 0xfffffffe && (ip & !mask == 0 || ip & !mask == !mask) { c.p(&format!("Bad mask /{} for address {}\n", mask.count_ones(), ip_str(ip))); return; }
            // overlap check against other interfaces
            for r in &refs {
                let dev = c.dev();
                for (o, oip, om) in dev.all_ips() {
                    if o == *r { continue; }
                    let m = mask.min(om);
                    if ip & m == oip & m {
                        let n = dev.if_name(o);
                        c.p(&format!("% {} overlaps with {}\n", ip_str(ip & mask), n));
                        return;
                    }
                }
                let sec = pat.ends_with("secondary");
                if let Some(l) = c.devm().l3_mut(*r) {
                    if sec { l.secondary.retain(|x| x.0 != ip); l.secondary.push((ip, mask)); } else { l.ip = Some((ip, mask)); l.dhcp = false; }
                }
            }
            c.changed();
            crate::ospf::ospf_recompute_all(c.sim);
        }
        "duplex auto" | "duplex full" | "duplex half" | "speed 10" | "speed 100" | "speed 1000" | "speed auto" => {
            let v = pat.rsplit(' ').next().unwrap().to_string();
            let is_duplex = pat.starts_with("duplex");
            for p in cur_ports(c) {
                if !is_duplex && v == "1000" && !c.dev().ports[p].gig { c.invalid(1); return; }
                let val = if neg { "auto".to_string() } else { v.clone() };
                if is_duplex { c.devm().ports[p].duplex = val; } else { c.devm().ports[p].speed = val; }
            }
            c.changed();
        }
        "switchport" => {
            if c.dev().kind != Kind::L3Switch { c.invalid(0); return; }
            for p in cur_ports(c) {
                let sw = !neg;
                c.devm().ports[p].switchport = sw;
                if !sw { c.devm().ports[p].l3 = L3::default(); }
            }
            relink(c.sim, d); c.changed();
        }
        "switchport mode access" | "switchport mode trunk" | "switchport mode dynamic auto" | "switchport mode dynamic desirable" | "switchport mode" => {
            if !require_switchport(c, 0) { return; }
            if pat == "switchport mode" && !neg { c.incomplete(); return; }
            let m = if neg { SwMode::DynAuto } else if pat.ends_with("access") { SwMode::Access } else if pat.ends_with("trunk") { SwMode::Trunk } else if pat.ends_with("desirable") { SwMode::DynDesirable } else { SwMode::DynAuto };
            for p in cur_ports(c) {
                if m == SwMode::Trunk && c.dev().ports[p].encap == Encap::Auto {
                    c.p("Command rejected: An interface whose trunk encapsulation is \"Auto\" can not be configured to \"trunk\" mode.\n");
                    return;
                }
                if (m == SwMode::DynAuto || m == SwMode::DynDesirable) && c.dev().ports[p].psec.enabled {
                    let n = c.dev().ports[p].name.clone();
                    c.p(&format!("Command rejected: {} is a dynamic port.\n", n)); return;
                }
                let pm = &mut c.devm().ports[p];
                pm.mode = m; pm.mode_set = !neg;
                if (m == SwMode::DynAuto || m == SwMode::DynDesirable) && pm.nonegotiate { pm.nonegotiate = false; }
            }
            relink(c.sim, d); c.changed();
        }
        "switchport access vlan <1-4094>" | "switchport access vlan" => {
            if !require_switchport(c, 0) { return; }
            let v = if neg { 1 } else { if !need(c, 1) { return; } c.n(0) as u16 };
            if !c.dev().vlan_exists(v) {
                c.p(&format!("% Access VLAN does not exist. Creating vlan {}\n", v));
                c.devm().cfg.vlans.insert(v, format!("VLAN{:04}", v));
            }
            for p in cur_ports(c) { c.devm().ports[p].access_vlan = v; }
            relink(c.sim, d); c.changed();
        }
        "switchport trunk native vlan <1-4094>" | "switchport trunk native vlan" => {
            if !require_switchport(c, 0) { return; }
            let v = if neg { 1 } else { if !need(c, 1) { return; } c.n(0) as u16 };
            for p in cur_ports(c) { c.devm().ports[p].native = v; }
            relink(c.sim, d); c.changed();
        }
        p if p.starts_with("switchport trunk allowed vlan") => {
            if !require_switchport(c, 0) { return; }
            for port in cur_ports(c) {
                let cur = c.dev().ports[port].allowed.clone();
                let newset = if neg { VlanSet::all() } else {
                    match p {
                        "switchport trunk allowed vlan" => { c.incomplete(); return; }
                        "switchport trunk allowed vlan all" => VlanSet::all(),
                        "switchport trunk allowed vlan none" => VlanSet::none(),
                        _ => {
                            let ids = parse_list(c.a(0), 1, 4094).unwrap();
                            let mut s = if p.ends_with("add <VLIST>") || p.ends_with("remove <VLIST>") { cur.clone() } else if p.ends_with("except <VLIST>") { VlanSet::all() } else { VlanSet::none() };
                            for v in ids { let v = v as u16; if p.ends_with("remove <VLIST>") || p.ends_with("except <VLIST>") { s.remove(v); } else { s.insert(v); } }
                            s
                        }
                    }
                };
                c.devm().ports[port].allowed = newset;
            }
            relink(c.sim, d); c.changed();
        }
        "switchport trunk encapsulation dot1q" | "switchport trunk encapsulation isl" | "switchport trunk encapsulation negotiate" => {
            if c.dev().kind != Kind::L3Switch { c.invalid(1); return; }
            if !require_switchport(c, 0) { return; }
            let e = if neg || pat.ends_with("negotiate") { Encap::Auto } else if pat.ends_with("isl") { Encap::Isl } else { Encap::Dot1q };
            for p in cur_ports(c) { c.devm().ports[p].encap = e; }
            c.changed();
        }
        "switchport nonegotiate" => {
            if !require_switchport(c, 0) { return; }
            for p in cur_ports(c) {
                if !neg && matches!(c.dev().ports[p].mode, SwMode::DynAuto | SwMode::DynDesirable) {
                    c.p("Command rejected: Conflict between 'nonegotiate' and 'dynamic' status.\n"); return;
                }
                c.devm().ports[p].nonegotiate = !neg;
            }
            relink(c.sim, d); c.changed();
        }
        "switchport voice vlan <1-4094>" => {
            if !require_switchport(c, 0) { return; }
            let v = c.n(0) as u16;
            for p in cur_ports(c) { c.devm().ports[p].voice_vlan = if neg { None } else { Some(v) }; }
            relink(c.sim, d); c.changed();
        }
        p if p.starts_with("switchport port-security") => {
            if !require_switchport(c, 0) { return; }
            for port in cur_ports(c) {
                let mode = c.dev().ports[port].mode;
                let name = c.dev().ports[port].name.clone();
                match p {
                    "switchport port-security" => {
                        if !neg && matches!(mode, SwMode::DynAuto | SwMode::DynDesirable) { c.p(&format!("Command rejected: {} is a dynamic port.\n", name)); return; }
                        if !neg && mode == SwMode::Trunk { c.p(&format!("Command rejected: {} is a trunk port.\n", name)); return; }
                        let pm = &mut c.devm().ports[port];
                        pm.psec.enabled = !neg;
                        if neg { pm.psec.learned.clear(); }
                    }
                    "switchport port-security maximum <1-132>" | "switchport port-security maximum" => {
                        let v = if neg { 1 } else { if !need(c, 1) { return; } c.n(0) as u32 };
                        c.devm().ports[port].psec.max = v;
                    }
                    "switchport port-security violation protect" | "switchport port-security violation restrict" | "switchport port-security violation shutdown" | "switchport port-security violation" => {
                        let v = if neg || p.ends_with("shutdown") { Viol::Shutdown } else if p.ends_with("restrict") { Viol::Restrict } else if p.ends_with("protect") { Viol::Protect } else { c.incomplete(); return; };
                        c.devm().ports[port].psec.violation = v;
                    }
                    "switchport port-security mac-address sticky" => {
                        let pm = &mut c.devm().ports[port];
                        pm.psec.sticky = !neg;
                        if neg { pm.psec.sticky_macs.clear(); }
                        else { let l: Vec<_> = pm.psec.learned.drain(..).collect(); pm.psec.sticky_macs.extend(l); }
                    }
                    "switchport port-security mac-address sticky <H.H.H>" | "switchport port-security mac-address <H.H.H>" => {
                        let mac = parse_mac(c.a(0)).unwrap();
                        let vlan = c.dev().ports[port].access_vlan;
                        let sticky = p.contains("sticky");
                        let pm = &mut c.devm().ports[port];
                        let list = if sticky { &mut pm.psec.sticky_macs } else { &mut pm.psec.static_macs };
                        list.retain(|x| x.0 != mac);
                        if !neg { list.push((mac, vlan)); }
                    }
                    _ => {}
                }
            }
            c.changed();
        }
        "spanning-tree portfast" | "spanning-tree portfast trunk" | "spanning-tree portfast disable" => {
            if !require_switchport(c, 0) { return; }
            for p in cur_ports(c) {
                let v = if neg { None } else if pat.ends_with("disable") { Some(false) } else { Some(true) };
                c.devm().ports[p].portfast = v;
                if v == Some(true) {
                    let n = c.dev().ports[p].name.clone();
                    c.p(&format!("%Warning: portfast should only be enabled on ports connected to a single\n host. Connecting hubs, concentrators, switches, bridges, etc... to this\n interface  when portfast is enabled, can cause temporary bridging loops.\n Use with CAUTION\n\n%Portfast has been configured on {} but will only\n have effect when the interface is in a non-trunking mode.\n", n));
                }
            }
            c.changed();
        }
        "spanning-tree bpduguard enable" | "spanning-tree bpduguard disable" => {
            if !require_switchport(c, 0) { return; }
            for p in cur_ports(c) { c.devm().ports[p].bpduguard = if neg { None } else { Some(pat.ends_with("enable")) }; }
            c.changed();
        }
        "spanning-tree cost <1-200000000>" => { let v = c.n(0) as u32; for p in cur_ports(c) { c.devm().ports[p].stp_cost = if neg { None } else { Some(v) }; } restp(c.sim, d); }
        "spanning-tree port-priority <0-240>" => {
            let v = c.n(0);
            if v % 16 != 0 { c.p("% Port Priority in increments of 16 is required\n"); return; }
            for p in cur_ports(c) { c.devm().ports[p].stp_prio = if neg { 128 } else { v as u8 }; }
            restp(c.sim, d);
        }
        "ip helper-address <A.B.C.D>" | "ip helper-address" => {
            if is_switchport_ctx(c) { c.invalid(1); return; }
            let ip = parse_ip(c.a(0));
            for r in cur_refs(c) {
                if let Some(l) = c.devm().l3_mut(r) {
                    if neg { match ip { Some(a) => l.helpers.retain(|x| *x != a), None => l.helpers.clear() } }
                    else if let Some(a) = ip { if !l.helpers.contains(&a) { l.helpers.push(a); } }
                }
            }
            c.changed();
        }
        "ip access-group <WORD> in" | "ip access-group <WORD> out" => {
            let name = c.a(0).to_string();
            let inbound = pat.ends_with("in");
            for r in cur_refs(c) {
                if let Some(l) = c.devm().l3_mut(r) {
                    let v = if neg { None } else { Some(name.clone()) };
                    if inbound { l.acl_in = v; } else { l.acl_out = v; }
                }
            }
            c.changed();
        }
        "ip nat inside" | "ip nat outside" => {
            let v = if neg { 0 } else if pat.ends_with("inside") { 1 } else { 2 };
            for r in cur_refs(c) { if let Some(l) = c.devm().l3_mut(r) { l.nat = v; } }
            c.changed();
        }
        "cdp enable" => { let n = neg; for p in cur_ports(c) { c.devm().ports[p].cdp = !n; } }
        "ip ospf cost <1-65535>" | "ip ospf hello-interval <1-65535>" | "ip ospf dead-interval <1-65535>" | "ip ospf priority <0-255>" | "ip ospf network point-to-point" | "ip ospf network broadcast" | "bandwidth <1-10000000>"
            | "ip ospf cost" | "ip ospf hello-interval" | "ip ospf dead-interval" | "ip ospf priority" | "ip ospf network" | "bandwidth" => {
            if !neg && !pat.ends_with('>') && !pat.ends_with("point-to-point") && !pat.ends_with("broadcast") { c.incomplete(); return; }
            let words: Vec<&str> = pat.split_whitespace().collect();
            let numeric = pat.ends_with('>');
            let prefix = words[..words.len() - if numeric { 1 } else { 0 }].join(" ");
            let line = if numeric { format!("{} {}", prefix, c.a(0)) } else { pat.to_string() };
            let prefix = if pat.starts_with("ip ospf network") { "ip ospf network".to_string() } else { prefix };
            for r in cur_refs(c) {
                if let Some(l) = c.devm().l3_mut(r) {
                    l.extra.retain(|x| !(x == &prefix || x.starts_with(&format!("{} ", prefix))));
                    if !neg { l.extra.push(line.clone()); }
                }
            }
            c.changed();
            crate::ospf::ospf_recompute_all(c.sim);
        }
        "encapsulation dot1Q <1-4094>" | "encapsulation dot1Q <1-4094> native" => {
            let v = c.n(0) as u16;
            let native = pat.ends_with("native");
            for r in cur_refs(c) {
                if let IfRef::Sub(i) = r {
                    let parent = c.dev().subifs[i].parent;
                    if !neg && c.dev().subifs.iter().enumerate().any(|(j, s)| j != i && s.parent == parent && s.encap == Some(v)) {
                        c.p(&format!("%Configuration of multiple subinterfaces of the same main\n interface with the same VID ({}) is not permitted.\n This VID is already configured on {}.\n", v, c.dev().if_name(IfRef::Sub(c.dev().subifs.iter().position(|s| s.parent == parent && s.encap == Some(v)).unwrap()))));
                        return;
                    }
                    let s = &mut c.devm().subifs[i];
                    if neg { s.encap = None; s.native = false; } else { s.encap = Some(v); s.native = native; }
                }
            }
            c.changed(); crate::ospf::ospf_recompute_all(c.sim);
        }

        // ---------------- line ----------------
        "password <LINE>" | "password" => {
            let v = if neg { None } else { if !need(c, 1) { return; } Some(strip_type(c.a(0))) };
            for_lines(c, |l| l.password = v.clone());
            c.changed();
        }
        "login" | "login local" => {
            let m = if neg { LoginMode::None } else if pat.ends_with("local") { LoginMode::Local } else { LoginMode::Line };
            let is_con = matches!(&c.s.mode, Mode::Line { kind, .. } if kind == "con");
            if m == LoginMode::Line && !neg {
                let missing = match &c.s.mode { Mode::Line { kind, lo, .. } => if kind == "con" { c.dev().cfg.con.password.is_none() } else if kind == "aux" { c.dev().cfg.aux.password.is_none() } else { c.dev().cfg.vty[*lo].password.is_none() }, _ => false };
                if missing && is_con { c.p("% Login disabled on line 0, until 'password' is set\n"); }
            }
            for_lines(c, |l| l.login = m.clone());
            c.changed();
        }
        p if p.starts_with("transport input") => {
            let v = p.trim_start_matches("transport input ").replace('+', " ");
            let v = if neg { None } else { Some(v) };
            for_lines(c, |l| l.transport = v.clone());
            c.changed();
        }
        "exec-timeout <0-35791>" | "exec-timeout <0-35791> <0-2147483>" => {
            let v = if neg { None } else { Some((c.n(0) as u32, if c.args.len() > 1 { c.n(1) as u32 } else { 0 })) };
            for_lines(c, |l| l.exec_timeout = v);
            c.changed();
        }
        "logging synchronous" => { let v = !neg; for_lines(c, |l| l.logging_sync = v); c.changed(); }
        "access-class <WORD> in" => { let v = if neg { None } else { Some(c.a(0).to_string()) }; for_lines(c, |l| l.access_class = v.clone()); c.changed(); }
        "privilege level <0-15>" => { let v = if neg { None } else { Some(c.n(0) as u8) }; for_lines(c, |l| l.privilege = v); c.changed(); }

        // ---------------- vlan ----------------
        "name <WORD>" => {
            if let Mode::Vlan(ids) = c.s.mode.clone() {
                for v in ids { let n = if neg { format!("VLAN{:04}", v) } else { c.a(0).to_string() }; c.devm().cfg.vlans.insert(v, n); }
                c.changed();
            }
        }

        // ---------------- dhcp pool ----------------
        "network <A.B.C.D> <A.B.C.D>" if matches!(c.s.mode, Mode::Dhcp(_)) => {
            let (n, m) = (c.ip(0), c.ip(1));
            with_pool(c, |p| p.network = Some((n & m, m)));
        }
        "default-router <A.B.C.D>" => { let v = c.ip(0); with_pool(c, |p| p.router = Some(v)); }
        "dns-server <A.B.C.D>" => { let v = c.ip(0); with_pool(c, |p| p.dns = Some(v)); }
        "domain-name <WORD>" => { let v = c.a(0).to_string(); with_pool(c, |p| p.domain = Some(v.clone())); }
        p if p.starts_with("lease") => { let v = if p.ends_with("infinite") { 0 } else { c.n(0) as u32 }; with_pool(c, |pl| pl.lease_days = v); }

        // ---------------- ospf ----------------
        "network <A.B.C.D> <A.B.C.D> area <0-4294967295>" => {
            let n = OspfNet { net: c.ip(0), wildcard: c.ip(1), area: c.n(2) as u32 };
            let neg = neg;
            with_ospf(c, |o| { o.networks.retain(|x| !(x.net == n.net && x.wildcard == n.wildcard)); if !neg { o.networks.push(n.clone()); } });
            crate::ospf::ospf_recompute_all(c.sim);
        }
        "router-id <A.B.C.D>" => {
            let v = if neg { None } else { Some(c.ip(0)) };
            with_ospf(c, |o| o.router_id = v);
            c.p("Reload or use \"clear ip ospf process\" command, for this to take effect\n");
            crate::ospf::ospf_recompute_all(c.sim);
        }
        "passive-interface <IF>" => {
            let dev = c.dev();
            let Some(r) = l3::find_l3_by_name(dev, c.a(0)) else { c.invalid(1); return };
            let n = dev.if_name(r);
            let neg = neg;
            with_ospf(c, |o| { o.passive.retain(|x| *x != n); if !neg { o.passive.push(n.clone()); } });
            crate::ospf::ospf_recompute_all(c.sim);
        }
        "passive-interface default" => { let v = !neg; with_ospf(c, |o| { o.passive_default = v; o.passive.clear(); }); crate::ospf::ospf_recompute_all(c.sim); }
        "default-information originate" => { let v = !neg; with_ospf(c, |o| o.default_originate = v); crate::ospf::ospf_recompute_all(c.sim); }
        "auto-cost reference-bandwidth <1-4294967>" => {
            let v = if neg { None } else { Some(c.n(0) as u32) };
            with_ospf(c, |o| o.auto_cost_ref = v);
            if v.is_some() { c.p("% OSPF: Reference bandwidth is changed.\n        Please ensure reference bandwidth is consistent across all routers.\n"); }
            crate::ospf::ospf_recompute_all(c.sim);
        }

        // ---------------- named / numbered ACL entries ----------------
        "permit <LINE>" | "deny <LINE>" | "<1-2147483647> permit <LINE>" | "<1-2147483647> deny <LINE>" | "remark <LINE>" | "<1-2147483647>" => {
            let Mode::Acl { name, ext } = c.s.mode.clone() else { return };
            let has_seq = pat.starts_with('<');
            let seq: Option<u32> = if has_seq { c.a(0).parse().ok() } else { None };
            if pat == "<1-2147483647>" {
                if neg { c.devm().cfg.acls.get_mut(&name).map(|a| a.entries.retain(|e| Some(e.seq) != seq)); } else { c.incomplete(); }
                return;
            }
            let action = if pat.contains("permit") { "permit" } else if pat.contains("deny") { "deny" } else { "remark" };
            let body = c.a(if has_seq { 1 } else { 0 }).to_string();
            let text = format!("{} {}", action, body);
            let entry = if action == "remark" { Ok(AclEntry { seq: 0, permit: true, proto: AclProto::Ip, src: (0, 0), sport: PortMatch::Any, dst: (0, 0), dport: PortMatch::Any, extended: ext, established: false, icmp_type: None, log: false, remark: Some(body.clone()), hits: 0 }) } else { parse_acl_entry(&text, ext) };
            match entry {
                Ok(mut e) => {
                    let acl = c.devm().cfg.acls.get_mut(&name).unwrap();
                    if neg { acl.entries.retain(|x| !(x.permit == e.permit && x.src == e.src && x.dst == e.dst && x.proto == e.proto && x.dport == e.dport)); return; }
                    e.seq = seq.unwrap_or_else(|| acl.entries.iter().map(|x| x.seq).max().unwrap_or(0) + 10);
                    if acl.entries.iter().any(|x| x.seq == e.seq) { c.p("% Duplicate sequence number\n"); return; }
                    acl.entries.push(e);
                    acl.entries.sort_by_key(|x| x.seq);
                    c.changed();
                }
                Err(i) => c.invalid(i + if has_seq { 1 } else { 0 }),
            }
        }
        _ => c.p("% Command not supported in this simulator yet\n"),
    }
}

fn owner_of(c: &Ctx) -> usize {
    // output goes to whichever console holds this session (local console or a remote client)
    let d = c.s.dev;
    if c.s.vty { c.sim.consoles.iter().position(|k| k.remote.as_ref().map_or(false, |r| r.target == d)).unwrap_or(d) } else { d }
}
fn rest_after(s: &str, n: usize) -> String {
    let t = tokenize(s);
    t.get(n).map(|x| s[x.1..].to_string()).unwrap_or_default()
}
// "0 cisco" / "5 $1$..." / "7 0822..." / "cisco"
fn strip_type(v: &str) -> String {
    let v = v.trim();
    if let Some(rest) = v.strip_prefix("0 ") { return rest.to_string(); }
    if let Some(rest) = v.strip_prefix("7 ") { return decode7(rest.trim()).unwrap_or_else(|| rest.to_string()); }
    v.to_string()
}
fn decode7(s: &str) -> Option<String> {
    const XLAT: &[u8] = b"dsfd;kfoA,.iyewrkldJKDHSUBsgvca69834ncxv9873254k;fg87";
    if s.len() < 4 || s.len() % 2 != 0 { return None; }
    let seed: usize = s[..2].parse().ok()?;
    let mut out = String::new();
    for i in 0..(s.len() - 2) / 2 {
        let b = u8::from_str_radix(&s[2 + i * 2..4 + i * 2], 16).ok()?;
        out.push((b ^ XLAT[(seed + i) % XLAT.len()]) as char);
    }
    Some(out)
}
fn for_lines(c: &mut Ctx, f: impl Fn(&mut Line)) {
    let Mode::Line { kind, lo, hi } = c.s.mode.clone() else { return };
    let dm = c.devm();
    match kind.as_str() {
        "con" => f(&mut dm.cfg.con),
        "aux" => f(&mut dm.cfg.aux),
        _ => for i in lo..=hi { f(&mut dm.cfg.vty[i]); },
    }
}
fn with_pool(c: &mut Ctx, f: impl Fn(&mut DhcpPool)) {
    let Mode::Dhcp(n) = c.s.mode.clone() else { return };
    if let Some(p) = c.devm().cfg.dhcp_pools.iter_mut().find(|p| p.name == n) { f(p); }
    c.changed();
}
fn with_ospf(c: &mut Ctx, f: impl Fn(&mut Ospf)) {
    let Mode::Router(pid) = c.s.mode.clone() else { return };
    if let Some(o) = c.devm().cfg.ospf.iter_mut().find(|o| o.pid == pid) { f(o); }
    c.changed();
}
fn relink(sim: &mut Sim, d: usize) {
    sim.dtp_sync(d);
    // re-run DTP on neighbors too (their oper mode depends on ours)
    let peers: Vec<usize> = sim.dev(d).ports.iter().filter_map(|p| p.peer.map(|x| x.0)).collect();
    for p in &peers { if sim.dev(*p).kind.is_switch() { sim.dtp_sync(*p); sim.stp_sync(*p); sim.svi_sync(*p); } }
    if sim.dev(d).kind.is_switch() { sim.stp_sync(d); sim.svi_sync(d); }
    crate::ospf::ospf_recompute_all(sim);
}
fn restp(sim: &mut Sim, d: usize) {
    let vl: Vec<u16> = sim.dev(d).stp.keys().copied().collect();
    for v in vl { sim.stp_recompute(d, v); sim.stp_send(d, v); }
}

fn enter_interface(c: &mut Ctx) {
    let spec = c.a(0).to_string();
    let Some((t, num)) = split_ifname(&spec) else { c.invalid(1); return };
    let d = c.d();
    match t {
        "vlan" => {
            if !c.dev().kind.is_switch() { c.invalid(1); return; }
            let Ok(v) = num.parse::<u16>() else { c.invalid(1); return };
            if v == 0 || v > 4094 { c.invalid(1); return; }
            if c.neg { if v != 1 { c.devm().svis.retain(|s| s.vlan != v); } return; }
            if !c.dev().svis.iter().any(|s| s.vlan == v) {
                c.devm().svis.push(Svi { vlan: v, l3: L3::default(), line_up: false });
                c.devm().svis.sort_by_key(|s| s.vlan);
                c.sim.log(d, &format!("%LINK-5-CHANGED: Interface Vlan{}, changed state to up", v));
                c.sim.svi_sync(d);
            }
            c.s.mode = Mode::If { refs: vec![IfRef::Svi(v)], range: false };
        }
        "loopback" => {
            if c.dev().kind == Kind::Switch { c.invalid(1); return; }
            let Ok(n) = num.parse::<u32>() else { c.invalid(1); return };
            if c.neg { c.devm().loopbacks.retain(|l| l.num != n); crate::ospf::ospf_recompute_all(c.sim); return; }
            if !c.dev().loopbacks.iter().any(|l| l.num == n) {
                c.devm().loopbacks.push(Loopback { num: n, l3: L3::default() });
                c.devm().loopbacks.sort_by_key(|l| l.num);
                c.sim.log(d, &format!("%LINK-5-CHANGED: Interface Loopback{}, changed state to up", n));
                c.sim.log(d, &format!("%LINEPROTO-5-UPDOWN: Line protocol on Interface Loopback{}, changed state to up", n));
            }
            c.s.mode = Mode::If { refs: vec![IfRef::Loop(n)], range: false };
        }
        _ => {
            if let Some((base, sub)) = num.split_once('.') {
                let Some(p) = c.dev().find_port(&format!("{}{}", t, base)) else { c.invalid(1); return };
                if c.dev().ports[p].switchport { c.invalid(1); return; }
                let Ok(sn) = sub.parse::<u32>() else { c.invalid(1); return };
                if c.neg { c.devm().subifs.retain(|s| !(s.parent == p && s.num == sn)); crate::ospf::ospf_recompute_all(c.sim); return; }
                let idx = match c.dev().subifs.iter().position(|s| s.parent == p && s.num == sn) {
                    Some(i) => i,
                    None => {
                        c.devm().subifs.push(SubIf { parent: p, num: sn, encap: None, native: false, l3: L3::default() });
                        let n = c.dev().subifs.len() - 1;
                        let name = c.dev().if_name(IfRef::Sub(n));
                        if c.dev().ports[p].line_up {
                            c.sim.log(d, &format!("%LINK-5-CHANGED: Interface {}, changed state to up", name));
                            c.sim.log(d, &format!("%LINEPROTO-5-UPDOWN: Line protocol on Interface {}, changed state to up", name));
                        }
                        n
                    }
                };
                c.s.mode = Mode::If { refs: vec![IfRef::Sub(idx)], range: false };
            } else {
                let Some(p) = c.dev().find_port(&spec) else { c.invalid(1); return };
                c.s.mode = Mode::If { refs: vec![IfRef::Port(p)], range: false };
            }
        }
    }
}

// "fa0/1 - 24 , gi0/1-2"
fn parse_range(dev: &Device, spec: &str) -> Option<Vec<usize>> {
    let mut out = vec![];
    for part in spec.split(',') {
        let part: String = part.chars().filter(|c| !c.is_whitespace()).collect();
        if part.is_empty() { return None; }
        let (start, end) = match part.rsplit_once('-') { Some((a, b)) if !b.contains('/') => (a.to_string(), Some(b.parse::<u32>().ok()?)), _ => (part.clone(), None) };
        let (t, num) = split_ifname(&start)?;
        let (slot, first) = num.rsplit_once('/')?;
        let first: u32 = first.parse().ok()?;
        let last = end.unwrap_or(first);
        if last < first { return None; }
        for n in first..=last {
            let p = dev.find_port(&format!("{}{}/{}", t, slot, n))?;
            if !out.contains(&p) { out.push(p); }
        }
    }
    Some(out)
}

// ---------------- ACL entry parser ----------------
// standard: permit|deny {any | host A | A [wildcard]}
// extended: permit|deny proto src [port] dst [port] [established|echo|echo-reply]
pub fn parse_acl_entry(text: &str, ext: bool) -> Result<AclEntry, usize> {
    let t: Vec<String> = text.split_whitespace().map(|s| s.to_ascii_lowercase()).collect();
    let mut i = 0;
    let permit = match t.get(0).map(|s| s.as_str()) { Some(x) if "permit".starts_with(x) => true, Some(x) if "deny".starts_with(x) => false, _ => return Err(0) };
    i += 1;
    let mut e = AclEntry { seq: 0, permit, proto: AclProto::Ip, src: (0, 0), sport: PortMatch::Any, dst: (0, 0), dport: PortMatch::Any, extended: ext, established: false, icmp_type: None, log: false, remark: None, hits: 0 };
    if ext {
        e.proto = match t.get(i).map(|s| s.as_str()) { Some("ip") => AclProto::Ip, Some("icmp") => AclProto::Icmp, Some("tcp") => AclProto::Tcp, Some("udp") => AclProto::Udp, None => return Err(i), _ => return Err(i) };
        i += 1;
    }
    let addr = |i: &mut usize, wild_default_host: bool| -> Result<(u32, u32), usize> {
        match t.get(*i).map(|s| s.as_str()) {
            Some("any") => { *i += 1; Ok((0, 0xffffffff)) }
            Some("host") => { *i += 1; let a = t.get(*i).and_then(|s| parse_ip(s)).ok_or(*i)?; *i += 1; Ok((a, 0)) }
            Some(s) => {
                let a = parse_ip(s).ok_or(*i)?; *i += 1;
                match t.get(*i).and_then(|s| parse_ip(s)) {
                    Some(w) => { *i += 1; Ok((a & !w, w)) }
                    None => if wild_default_host { Ok((a, 0)) } else { Err(*i) },
                }
            }
            None => Err(*i),
        }
    };
    let port = |i: &mut usize| -> Result<PortMatch, usize> {
        let op = match t.get(*i).map(|s| s.as_str()) { Some(x @ ("eq" | "neq" | "gt" | "lt" | "range")) => x.to_string(), _ => return Ok(PortMatch::Any) };
        *i += 1;
        let pn = |s: Option<&String>| -> Option<u16> { let s = s?; s.parse().ok().or(match s.as_str() { "www" | "http" => Some(80), "https" => Some(443), "telnet" => Some(23), "ftp" => Some(21), "smtp" => Some(25), "domain" => Some(53), "ssh" | "22" => Some(22), "bootps" => Some(67), "bootpc" => Some(68), "tftp" => Some(69), "pop3" => Some(110), "snmp" => Some(161), _ => None }) };
        let a = pn(t.get(*i)).ok_or(*i)?; *i += 1;
        Ok(match op.as_str() {
            "eq" => PortMatch::Eq(a), "neq" => PortMatch::Neq(a), "gt" => PortMatch::Gt(a), "lt" => PortMatch::Lt(a),
            _ => { let b = pn(t.get(*i)).ok_or(*i)?; *i += 1; PortMatch::Range(a, b) }
        })
    };
    e.src = addr(&mut i, !ext)?;
    if ext {
        if matches!(e.proto, AclProto::Tcp | AclProto::Udp) { e.sport = port(&mut i)?; }
        e.dst = addr(&mut i, false)?;
        if matches!(e.proto, AclProto::Tcp | AclProto::Udp) { e.dport = port(&mut i)?; }
        while let Some(x) = t.get(i) {
            match x.as_str() {
                "established" if e.proto == AclProto::Tcp => e.established = true,
                "echo" | "echo-reply" | "unreachable" | "time-exceeded" if e.proto == AclProto::Icmp => e.icmp_type = Some(x.clone()),
                "log" => e.log = true,
                _ => return Err(i),
            }
            i += 1;
        }
    } else if i < t.len() { if t[i] == "log" && i + 1 == t.len() { e.log = true; } else { return Err(i); } }
    Ok(e)
}

// ---------------- persistence / misc ----------------
pub fn save_startup(sim: &mut Sim, d: usize) {
    let text = crate::show::running_config(sim, d, true);
    let dm = sim.devm(d);
    dm.startup = Some(text);
    dm.config_changed = false;
}
pub fn load_startup_into_running(sim: &mut Sim, d: usize, out: &mut String) {
    let Some(text) = sim.dev(d).startup.clone() else { out.push_str("%% Non-volatile configuration memory invalid or not present\n"); return; };
    apply_config(sim, d, &text);
    out.push_str(&format!("\n{} bytes copied in 0.416 secs (0 bytes/sec)\n", text.len()));
}
// Replay a config through the CLI quietly.
pub fn apply_config(sim: &mut Sim, d: usize, text: &str) {
    let q = sim.quiet;
    sim.quiet = true;
    let mut s = Session::new(d, false);
    s.mode = Mode::Config;
    let mut out = String::new();
    // interfaces whose block appears without " shutdown" come up enabled (IOS boot semantics)
    let mut seen: Vec<(String, bool)> = vec![];
    for raw in text.lines() {
        if let Some(n) = raw.strip_prefix("interface ") { seen.push((n.trim().to_string(), false)); }
        else if raw.trim() == "shutdown" && raw.starts_with(' ') { if let Some(x) = seen.last_mut() { x.1 = true; } }
        else if !raw.starts_with(' ') && !raw.trim().is_empty() && raw.trim() != "!" { if let Some(x) = seen.last_mut() { if x.0.is_empty() { } } }
    }
    for raw in text.lines() {
        let l = raw.trim_end();
        let t = l.trim();
        if t.is_empty() || t == "end" { continue; }
        if t.starts_with('!') && !matches!(s.state, SState::Banner { .. }) { continue; }
        if !raw.starts_with(' ') && !matches!(s.state, SState::Banner { .. }) && s.mode != Mode::Config { s.mode = Mode::Config; }
        session_input(sim, &mut s, t, &mut out);
        if s.mode == Mode::Priv { s.mode = Mode::Config; }
    }
    let mut touched = false;
    for (name, shut) in seen {
        if shut || name.contains('.') { continue; }
        if let Some(p) = sim.dev(d).find_port(&name) {
            if !sim.dev(d).ports[p].switchport && sim.dev(d).ports[p].shutdown { sim.devm(d).ports[p].shutdown = false; touched = true; }
        }
    }
    if touched { sim.links_changed(&[d]); }
    sim.quiet = q;
}
pub fn reload(sim: &mut Sim, s: &mut Session, out: &mut String) {
    let d = s.dev;
    let startup = sim.dev(d).startup.clone();
    let kind = sim.dev(d).kind;
    let name = kind.default_prefix().replace("Multilayer ", "");
    // reset configuration but keep cabling and MACs
    let peers: Vec<Option<(usize, usize)>> = sim.dev(d).ports.iter().map(|p| p.peer).collect();
    let base = sim.dev(d).base_mac;
    let mut fresh = Device::new(d, kind, &name, base);
    for (i, p) in peers.into_iter().enumerate() { fresh.ports[i].peer = p; fresh.ports[i].mac = sim.dev(d).ports[i].mac; }
    fresh.startup = startup.clone();
    fresh.booted_at = sim.now;
    sim.devs[d] = Some(fresh);
    if let Some(t) = startup { apply_config(sim, d, &t); }
    sim.devm(d).config_changed = false;
    sim.links_changed(&[d]);
    s.mode = Mode::User;
    s.state = SState::PressReturn;
    out.push_str("\n\nSystem Bootstrap, Version 15.1(4)M4, RELEASE SOFTWARE (fc1)\nInitializing memory for ECC\n..\nBoot process completed.\n\nPress RETURN to get started!\n\n");
}
pub fn gen_rsa(sim: &mut Sim, d: usize, bits: u32, out: &mut String) {
    if !(360..=4096).contains(&bits) { out.push_str("% You must specify a modulus between 360 and 4096 bits\n"); return; }
    out.push_str(&format!("% Generating {} bit RSA keys, keys will be non-exportable...[OK]\n", bits));
    let had = sim.dev(d).cfg.rsa_bits.is_some();
    sim.devm(d).cfg.rsa_bits = Some(bits);
    if !had { sim.consoles[d].log("%SSH-5-ENABLED: SSH 1.99 has been enabled"); }
    if bits < 768 { sim.devm(d).cfg.ssh_version = None; }
    sim.devm(d).config_changed = true;
}
pub fn set_banner(sim: &mut Sim, d: usize, kind: &str, text: &str) { set_banner_opt(sim, d, kind, Some(text.to_string())); }
fn set_banner_opt(sim: &mut Sim, d: usize, kind: &str, text: Option<String>) {
    let dm = sim.devm(d);
    if kind == "motd" { dm.cfg.banner_motd = text; } else { dm.cfg.banner_login = text; }
}
