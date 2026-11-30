// IOS command-line engine: consoles, sessions, modes, login/enable/confirm states, the
// command trie (abbreviations, ?, Tab, errors with ^ markers) and dispatch to cmds.rs.
use crate::device::*;
use crate::sim::*;
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Clone, PartialEq, Debug)]
pub enum Mode {
    User, Priv, Config,
    If { refs: Vec<IfRef>, range: bool },
    Line { kind: String, lo: usize, hi: usize },
    Vlan(Vec<u16>),
    Dhcp(String),
    Router(u32),
    Acl { name: String, ext: bool },
}
impl Mode {
    pub fn key(&self) -> char {
        match self {
            Mode::User => 'U', Mode::Priv => 'P', Mode::Config => 'C',
            Mode::If { refs, .. } => if refs.iter().any(|r| matches!(r, IfRef::Sub(_))) { 'S' } else { 'I' },
            Mode::Line { .. } => 'L', Mode::Vlan(_) => 'V', Mode::Dhcp(_) => 'D', Mode::Router(_) => 'R',
            Mode::Acl { ext, .. } => if *ext { 'E' } else { 'A' },
        }
    }
    pub fn is_config(&self) -> bool { !matches!(self, Mode::User | Mode::Priv) }
}

#[derive(Clone, PartialEq, Debug)]
pub enum SState {
    Normal,
    PressReturn,
    LoginUser,
    LoginPass { user: Option<String>, tries: u32 },
    EnablePass { tries: u32 },
    Confirm { action: String },
    Filename { action: String },
    Modulus,
    Banner { kind: String, delim: char, text: String },
    SaveQuestion,
}

#[derive(Clone)]
pub struct Session { pub dev: usize, pub mode: Mode, pub state: SState, pub vty: bool, pub user: Option<String>, pub from_ip: u32, pub closed: bool }
impl Session {
    pub fn new(dev: usize, vty: bool) -> Session { Session { dev, mode: Mode::User, state: SState::Normal, vty, user: None, from_ip: 0, closed: false } }
}

#[derive(Clone)]
pub struct Remote { pub target: usize, pub sess: Session, pub proto: String, pub ip: u32 }

#[derive(Clone)]
pub struct Console {
    pub dev: usize,
    pub host: bool,
    pub out: String,
    pub sess: Session,
    pub remote: Option<Remote>,
}
impl Console {
    pub fn new(dev: usize, kind: Kind) -> Console {
        let mut c = Console { dev, host: kind.is_host(), out: String::new(), sess: Session::new(dev, false), remote: None };
        if !c.host { c.sess.state = SState::PressReturn; c.out = boot_text(kind); }
        c
    }
    pub fn write(&mut self, s: &str) { self.out.push_str(s); self.trim_out(); }
    // unread output (e.g. ping -t with nobody reading) must not grow without bound
    fn trim_out(&mut self) {
        const MAX: usize = 1 << 20;
        if self.out.len() > MAX { let mut cut = self.out.len() - MAX / 2; while !self.out.is_char_boundary(cut) { cut += 1; } self.out.drain(..cut); }
    }
    pub fn log(&mut self, msg: &str) {
        if !self.out.is_empty() && !self.out.ends_with('\n') { self.out.push('\n'); }
        self.out.push_str(msg);
        self.out.push('\n');
        self.trim_out();
    }
}

fn boot_text(kind: Kind) -> String {
    let model = match kind { Kind::Router => "CISCO2911/K9", Kind::Switch => "WS-C2960-24TT-L", _ => "WS-C3560-24PS" };
    let _ = model;
    "\n\nPress RETURN to get started!\n\n\n".to_string()
}

pub fn prompt(sim: &Sim, s: &Session) -> String {
    let h = sim.dev(s.dev).name().to_string();
    match &s.state {
        SState::PressReturn => return String::new(),
        SState::LoginUser => return "Username: ".into(),
        SState::LoginPass { .. } | SState::EnablePass { .. } => return "Password: ".into(),
        SState::Filename { action } => return if action == "copy-rs" { "Destination filename [running-config]? ".into() } else { "Destination filename [startup-config]? ".into() },
        SState::Confirm { action } => return match action.as_str() {
            "reload" => "Proceed with reload? [confirm]".into(),
            "erase" => "Erasing the nvram filesystem will remove all configuration files! Continue? [confirm]".into(),
            _ => "[confirm]".into(),
        },
        SState::SaveQuestion => return "System configuration has been modified. Save? [yes/no]:".into(),
        SState::Modulus => return "How many bits in the modulus [512]: ".into(),
        SState::Banner { .. } => return String::new(),
        SState::Normal => {}
    }
    let m: String = match &s.mode {
        Mode::User => ">".into(),
        Mode::Priv => "#".into(),
        Mode::Config => "(config)#".into(),
        Mode::If { refs, range } => if *range { "(config-if-range)#".into() } else if refs.iter().any(|r| matches!(r, IfRef::Sub(_))) { "(config-subif)#".into() } else { "(config-if)#".into() },
        Mode::Line { .. } => "(config-line)#".into(),
        Mode::Vlan(_) => "(config-vlan)#".into(),
        Mode::Dhcp(_) => "(dhcp-config)#".into(),
        Mode::Router(_) => "(config-router)#".into(),
        Mode::Acl { ext, .. } => if *ext { "(config-ext-nacl)#".into() } else { "(config-std-nacl)#".into() },
    };
    format!("{}{}", h, m)
}

// ---------------- command trie ----------------
#[derive(Clone, Debug, PartialEq)]
pub enum Tok { Kw(String), Word, Line, Num(u64, u64), Ip, Mac, If, VList, Range }
#[derive(Clone, Default)]
pub struct Node { pub kids: Vec<(Tok, usize)>, pub cmd: Option<String> }
#[derive(Clone, Default)]
pub struct Trie { pub nodes: Vec<Node> }

fn parse_tok(t: &str) -> Tok {
    match t {
        "<WORD>" => Tok::Word, "<LINE>" => Tok::Line, "<A.B.C.D>" => Tok::Ip, "<H.H.H>" => Tok::Mac,
        "<IF>" => Tok::If, "<VLIST>" => Tok::VList, "<RANGE>" => Tok::Range,
        _ if t.starts_with('<') && t.ends_with('>') && t.contains('-') => {
            let inner = &t[1..t.len() - 1];
            let (a, b) = inner.split_once('-').unwrap();
            Tok::Num(a.parse().unwrap_or(0), b.parse().unwrap_or(u64::MAX))
        }
        _ => Tok::Kw(t.to_ascii_lowercase()),
    }
}
// expand "{a|b}" and "[x]" into concrete patterns
fn expand(pat: &str) -> Vec<String> {
    let toks: Vec<&str> = pat.split_whitespace().collect();
    let mut out: Vec<Vec<String>> = vec![vec![]];
    for t in toks {
        if t.starts_with('{') && t.ends_with('}') {
            let alts: Vec<&str> = t[1..t.len() - 1].split('|').collect();
            let mut n = vec![];
            for o in &out { for a in &alts { let mut v = o.clone(); v.extend(a.split('+').map(|x| x.to_string())); n.push(v); } }
            out = n;
        } else if t.starts_with('[') && t.ends_with(']') {
            let inner = &t[1..t.len() - 1];
            let mut n = vec![];
            for o in &out { n.push(o.clone()); let mut v = o.clone(); v.extend(inner.split('+').map(|x| x.to_string())); n.push(v); }
            out = n;
        } else { for o in out.iter_mut() { o.push(t.to_string()); } }
    }
    out.into_iter().map(|v| v.join(" ")).collect()
}
impl Trie {
    fn build(pats: &[&str]) -> Trie {
        let mut t = Trie { nodes: vec![Node::default()] };
        for p in pats {
            for e in expand(p) {
                let mut cur = 0;
                for tk in e.split_whitespace() {
                    let tok = parse_tok(tk);
                    let next = t.nodes[cur].kids.iter().find(|(k, _)| *k == tok).map(|x| x.1);
                    cur = match next { Some(n) => n, None => { t.nodes.push(Node::default()); let n = t.nodes.len() - 1; t.nodes[cur].kids.push((tok, n)); n } };
                }
                t.nodes[cur].cmd = Some(e.clone());
            }
        }
        t
    }
}

thread_local! { static TRIES: RefCell<HashMap<char, Trie>> = RefCell::new(HashMap::new()); }
pub fn with_trie<R>(mode: char, f: impl FnOnce(&Trie) -> R) -> R {
    TRIES.with(|t| {
        let mut m = t.borrow_mut();
        let tr = m.entry(mode).or_insert_with(|| {
            let pats: Vec<&str> = crate::cmds::PATTERNS.iter().filter(|(ms, _)| ms.contains(mode)).map(|x| x.1).collect();
            Trie::build(&pats)
        });
        f(tr)
    })
}

// tokens with their byte offsets
pub fn tokenize(line: &str) -> Vec<(String, usize)> {
    let mut v = vec![];
    let mut start = None;
    for (i, c) in line.char_indices() {
        if c.is_whitespace() { if let Some(s) = start.take() { v.push((line[s..i].to_string(), s)); } }
        else if start.is_none() { start = Some(i); }
    }
    if let Some(s) = start { v.push((line[s..].to_string(), s)); }
    v
}

pub enum Match { Cmd { pat: String, args: Vec<String>, kws: Vec<String> }, Invalid(usize), Incomplete, Ambiguous(String) }

fn tok_accepts(tok: &Tok, t: &str, next: Option<&str>) -> Option<(String, usize)> {
    // returns (value, tokens consumed)
    match tok {
        Tok::Word => Some((t.to_string(), 1)),
        Tok::Num(a, b) => t.parse::<u64>().ok().filter(|n| n >= a && n <= b).map(|n| (n.to_string(), 1)),
        Tok::Ip => crate::util::parse_ip(t).map(|_| (t.to_string(), 1)),
        Tok::Mac => crate::util::parse_mac(t).filter(|_| t.matches('.').count() == 2).map(|_| (t.to_string(), 1)),
        Tok::VList => crate::util::parse_list(t, 1, 4094).map(|_| (t.to_string(), 1)),
        Tok::If => {
            if t.chars().any(|c| c.is_ascii_digit()) { split_ifname(t).map(|_| (t.to_string(), 1)) }
            else if let Some(n) = next {
                let comb = format!("{}{}", t, n);
                if n.chars().next().map_or(false, |c| c.is_ascii_digit()) { split_ifname(&comb).map(|_| (comb, 2)) } else { None }
            } else { None }
        }
        _ => None,
    }
}

pub fn match_line(mode: char, line: &str) -> Match {
    let toks = tokenize(line);
    with_trie(mode, |tr| {
        let mut cur = 0;
        let mut args = vec![];
        let mut kws = vec![];
        let mut i = 0;
        while i < toks.len() {
            let (t, off) = &toks[i];
            let tl = t.to_ascii_lowercase();
            let node = &tr.nodes[cur];
            if node.kids.is_empty() { return Match::Invalid(*off); }
            // LINE / RANGE swallow the rest
            if let Some((_, n)) = node.kids.iter().find(|(k, _)| matches!(k, Tok::Line | Tok::Range)) {
                // keywords still take priority when they match exactly or uniquely
                let lits: Vec<&(Tok, usize)> = node.kids.iter().filter(|(k, _)| matches!(k, Tok::Kw(w) if w.starts_with(&tl))).collect();
                if lits.is_empty() {
                    args.push(line[*off..].trim_end().to_string());
                    cur = *n;
                    i = toks.len();
                    break;
                }
            }
            let exact = node.kids.iter().find(|(k, _)| matches!(k, Tok::Kw(w) if *w == tl));
            let lits: Vec<&(Tok, usize)> = node.kids.iter().filter(|(k, _)| matches!(k, Tok::Kw(w) if w.starts_with(&tl))).collect();
            let pick = if let Some(e) = exact { Some(e) } else if lits.len() == 1 { Some(lits[0]) } else if lits.len() > 1 {
                // a parameter that accepts it wins over ambiguity only for numbers/ips
                let p = node.kids.iter().find(|(k, _)| !matches!(k, Tok::Kw(_) | Tok::Word | Tok::Line | Tok::Range) && tok_accepts(k, t, toks.get(i + 1).map(|x| x.0.as_str())).is_some());
                if p.is_none() { return Match::Ambiguous(line[..off + t.len()].trim().to_string()); }
                p
            } else { None };
            if let Some((Tok::Kw(w), n)) = pick { kws.push(w.clone()); cur = *n; i += 1; continue; }
            // parameters, in a stable preference order
            let mut done = false;
            let order = [|k: &Tok| matches!(k, Tok::Num(..)), |k: &Tok| matches!(k, Tok::Ip), |k: &Tok| matches!(k, Tok::Mac), |k: &Tok| matches!(k, Tok::If), |k: &Tok| matches!(k, Tok::VList), |k: &Tok| matches!(k, Tok::Word), |k: &Tok| matches!(k, Tok::Line | Tok::Range)];
            for f in order.iter() {
                for (k, n) in node.kids.iter().filter(|(k, _)| f(k)) {
                    if matches!(k, Tok::Line | Tok::Range) { args.push(line[*off..].trim_end().to_string()); cur = *n; i = toks.len(); done = true; break; }
                    if let Some((v, c)) = tok_accepts(k, t, toks.get(i + 1).map(|x| x.0.as_str())) { args.push(v); cur = *n; i += c; done = true; break; }
                }
                if done { break; }
            }
            if !done { return Match::Invalid(*off); }
        }
        match &tr.nodes[cur].cmd {
            Some(p) => Match::Cmd { pat: p.clone(), args, kws },
            None => if toks.is_empty() { Match::Incomplete } else { Match::Incomplete },
        }
    })
}

// ---------------- help (?) and completion (Tab) ----------------
fn tok_help(t: &Tok, kw_help: &dyn Fn(&str) -> String) -> Vec<(String, String)> {
    match t {
        Tok::Kw(w) => vec![(if w == "dot1q" { "dot1Q".to_string() } else { w.clone() }, kw_help(w))],
        Tok::Word => vec![("WORD".into(), "Name / string".into())],
        Tok::Line => vec![("LINE".into(), "Text".into())],
        Tok::Num(a, b) => vec![(format!("<{}-{}>", a, b), "Number".into())],
        Tok::Ip => vec![("A.B.C.D".into(), "IP address".into())],
        Tok::Mac => vec![("H.H.H".into(), "48 bit mac address".into())],
        Tok::VList => vec![("WORD".into(), "VLAN IDs of the allowed VLANs when this port is in trunking mode".into())],
        Tok::Range => vec![("FastEthernet".into(), "FastEthernet IEEE 802.3".into()), ("GigabitEthernet".into(), "GigabitEthernet IEEE 802.3z".into())],
        Tok::If => vec![
            ("Ethernet".into(), "IEEE 802.3".into()),
            ("FastEthernet".into(), "FastEthernet IEEE 802.3".into()),
            ("GigabitEthernet".into(), "GigabitEthernet IEEE 802.3z".into()),
            ("Loopback".into(), "Loopback interface".into()),
            ("Vlan".into(), "Catalyst Vlans".into()),
        ],
    }
}
fn walk(tr: &Trie, toks: &[(String, usize)]) -> Option<usize> {
    let mut cur = 0;
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i].0.to_ascii_lowercase();
        let node = &tr.nodes[cur];
        let exact = node.kids.iter().find(|(k, _)| matches!(k, Tok::Kw(w) if *w == t));
        let lits: Vec<_> = node.kids.iter().filter(|(k, _)| matches!(k, Tok::Kw(w) if w.starts_with(&t))).collect();
        if let Some((_, n)) = exact { cur = *n; i += 1; continue; }
        if lits.len() == 1 { cur = lits[0].1; i += 1; continue; }
        if lits.len() > 1 { return None; }
        let mut ok = false;
        for (k, n) in &node.kids {
            if matches!(k, Tok::Line | Tok::Range) { return Some(*n); }
            if let Some((_, c)) = tok_accepts(k, &toks[i].0, toks.get(i + 1).map(|x| x.0.as_str())) { cur = *n; i += c; ok = true; break; }
        }
        if !ok { return None; }
    }
    Some(cur)
}
pub fn help(mode: char, line: &str) -> String {
    let partial = !line.is_empty() && !line.ends_with(' ');
    let toks = tokenize(line);
    with_trie(mode, |tr| {
        let (path, last) = if partial { (&toks[..toks.len() - 1], Some(toks.last().unwrap().0.to_ascii_lowercase())) } else { (&toks[..], None) };
        let Some(n) = walk(tr, path) else { return "% Unrecognized command\n".to_string() };
        let node = &tr.nodes[n];
        let kwh = |w: &str| crate::cmds::kw_help(w);
        match last {
            Some(p) => {
                let words: Vec<String> = node.kids.iter().filter_map(|(k, _)| if let Tok::Kw(w) = k { if w.starts_with(&p) { Some(w.clone()) } else { None } } else { None }).collect();
                if words.is_empty() { return "% Unrecognized command\n".into(); }
                format!("{}  \n", words.join("  "))
            }
            None => {
                let mut rows: Vec<(String, String)> = vec![];
                const HIDDEN: [&str; 7] = ["boot-end-marker", "boot-start-marker", "license", "ipv6", "version", "ip classless", "flow-export"];
                for (k, _) in &node.kids {
                    if n == 0 && mode == 'C' { if let Tok::Kw(w) = k { if HIDDEN.contains(&w.as_str()) { continue; } } }
                    for r in tok_help(k, &kwh) { if !rows.iter().any(|x| x.0 == r.0) { rows.push(r); } }
                }
                rows.sort_by(|a, b| {
                    let ka = a.0.starts_with('<') || a.0.chars().next().map_or(false, |c| c.is_ascii_uppercase());
                    let kb = b.0.starts_with('<') || b.0.chars().next().map_or(false, |c| c.is_ascii_uppercase());
                    kb.cmp(&ka).then(a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()))
                });
                if node.cmd.is_some() { rows.push(("<cr>".into(), String::new())); }
                if rows.is_empty() { return "% Unrecognized command\n".into(); }
                let w = rows.iter().map(|r| r.0.len()).max().unwrap_or(0).max(15) + 2;
                rows.iter().map(|(a, b)| if b.is_empty() { format!("  {}\n", a) } else { format!("  {}{}\n", crate::util::pad(a, w), b) }).collect()
            }
        }
    })
}
pub fn complete(mode: char, line: &str) -> String {
    if line.is_empty() || line.ends_with(' ') { return line.to_string(); }
    let toks = tokenize(line);
    with_trie(mode, |tr| {
        let Some(n) = walk(tr, &toks[..toks.len() - 1]) else { return line.to_string() };
        let (last, off) = toks.last().unwrap();
        let p = last.to_ascii_lowercase();
        let words: Vec<String> = tr.nodes[n].kids.iter().filter_map(|(k, _)| if let Tok::Kw(w) = k { if w.starts_with(&p) { Some(w.clone()) } else { None } } else { None }).collect();
        if words.len() == 1 { return format!("{}{} ", &line[..*off], if words[0] == "dot1q" { "dot1Q".to_string() } else { words[0].clone() }); }
        if let Some(w) = words.iter().find(|w| **w == p) { return format!("{}{} ", &line[..*off], w); }
        // interface type names: "gi" -> "GigabitEthernet", "fa0/1" stays
        if words.is_empty() && tr.nodes[n].kids.iter().any(|(k, _)| matches!(k, Tok::If | Tok::Range)) && p.chars().all(|c| c.is_ascii_alphabetic()) {
            let types = ["FastEthernet", "GigabitEthernet", "Vlan", "Loopback"];
            let m: Vec<&&str> = types.iter().filter(|t| t.to_ascii_lowercase().starts_with(&p)).collect();
            if m.len() == 1 { return format!("{}{}", &line[..*off], m[0]); }
        }
        line.to_string()
    })
}

// ---------------- input ----------------
pub fn console_input(sim: &mut Sim, id: usize, line: &str) {
    if sim.consoles[id].host {
        if sim.consoles[id].remote.is_some() { remote_input(sim, id, line); }
        else { crate::host::shell_input(sim, id, line); }
        return;
    }
    if sim.consoles[id].remote.is_some() { remote_input(sim, id, line); return; }
    let mut s = sim.consoles[id].sess.clone();
    let mut out = String::new();
    session_input(sim, &mut s, line, &mut out);
    sim.consoles[id].write(&out);
    // a command (ssh/telnet) may have opened a remote session meanwhile; keep the local session state
    sim.consoles[id].sess = s;
}
fn remote_input(sim: &mut Sim, id: usize, line: &str) {
    let mut r = sim.consoles[id].remote.clone().unwrap();
    let mut out = String::new();
    if !sim.exists(r.target) { sim.consoles[id].remote = None; sim.consoles[id].write("\n[Connection closed by foreign host]\n"); return; }
    session_input(sim, &mut r.sess, line, &mut out);
    sim.consoles[id].write(&out);
    if r.sess.closed {
        sim.consoles[id].remote = None;
        sim.consoles[id].write(&format!("\n[Connection to {} closed by foreign host]\n", crate::util::ip_str(r.ip)));
    } else { sim.consoles[id].remote = Some(r); }
}

pub fn open_remote(sim: &mut Sim, owner: usize, target: usize, proto: &str, user: Option<String>, ip: u32) {
    let mut s = Session::new(target, true);
    s.from_ip = sim.dev(owner).all_ips().first().map(|x| x.1).unwrap_or(0);
    let dev = sim.dev(target);
    let line = dev.cfg.vty[0].clone();
    let mut out = String::new();
    if let Some(b) = &dev.cfg.banner_motd { out.push_str(b); out.push('\n'); }
    match line.login {
        LoginMode::Local => {
            if proto == "ssh" { s.user = user.clone(); s.state = SState::LoginPass { user, tries: 0 }; }
            else { out.push_str("\nUser Access Verification\n\n"); s.state = SState::LoginUser; }
        }
        LoginMode::Line => {
            if line.password.is_none() {
                out.push_str("\nPassword required, but none set\n");
                sim.consoles[owner].write(&out);
                sim.consoles[owner].write(&format!("\n[Connection to {} closed by foreign host]\n", crate::util::ip_str(ip)));
                return;
            }
            out.push_str("\nUser Access Verification\n\n");
            s.state = SState::LoginPass { user: None, tries: 0 };
        }
        LoginMode::None => { if line.privilege == Some(15) { s.mode = Mode::Priv; } }
    }
    sim.consoles[owner].write(&out);
    sim.consoles[owner].remote = Some(Remote { target, sess: s, proto: proto.into(), ip });
}

fn auth_line_pw(sim: &Sim, s: &Session) -> Option<String> {
    let d = sim.dev(s.dev);
    if s.vty { d.cfg.vty[0].password.clone() } else { d.cfg.con.password.clone() }
}
fn login_mode(sim: &Sim, s: &Session) -> LoginMode {
    let d = sim.dev(s.dev);
    if s.vty { d.cfg.vty[0].login.clone() } else { d.cfg.con.login.clone() }
}
fn user_ok(sim: &Sim, s: &Session, user: &str, pw: &str) -> Option<Option<u8>> {
    sim.dev(s.dev).cfg.users.iter().find(|u| u.name == user && u.pw == pw).map(|u| u.privilege)
}

pub fn session_input(sim: &mut Sim, s: &mut Session, line: &str, out: &mut String) {
    match s.state.clone() {
        SState::PressReturn => {
            if let Some(b) = sim.dev(s.dev).cfg.banner_motd.clone() { out.push_str(&b); out.push('\n'); }
            match login_mode(sim, s) {
                LoginMode::Line if auth_line_pw(sim, s).is_some() => { out.push_str("\nUser Access Verification\n\n"); s.state = SState::LoginPass { user: None, tries: 0 }; }
                LoginMode::Local => { out.push_str("\nUser Access Verification\n\n"); s.state = SState::LoginUser; }
                _ => { s.state = SState::Normal; s.mode = Mode::User; }
            }
        }
        SState::LoginUser => {
            if line.trim().is_empty() { return; }
            s.state = SState::LoginPass { user: Some(line.trim().to_string()), tries: match s.state { _ => 0 } };
        }
        SState::LoginPass { user, tries } => {
            let ok = match login_mode(sim, s) {
                LoginMode::Local => user.as_deref().and_then(|u| user_ok(sim, s, u, line)).map(|p| { if p == Some(15) { s.mode = Mode::Priv; } else { s.mode = Mode::User; } true }).unwrap_or(false),
                _ => { let ok = auth_line_pw(sim, s).as_deref() == Some(line); if ok { s.mode = Mode::User; } ok }
            };
            if ok {
                s.state = SState::Normal;
                if login_mode(sim, s) == LoginMode::Local { s.user = user; }
                let pl = if s.vty { sim.dev(s.dev).cfg.vty[0].privilege } else { sim.dev(s.dev).cfg.con.privilege };
                if pl == Some(15) { s.mode = Mode::Priv; }
            } else if tries + 1 >= 3 {
                if login_mode(sim, s) == LoginMode::Local { out.push_str("% Login invalid\n\n"); } else { out.push_str("% Bad passwords\n\n"); }
                if s.vty { s.closed = true; } else { s.state = SState::PressReturn; out.push_str("\n\nPress RETURN to get started.\n\n"); }
            } else if login_mode(sim, s) == LoginMode::Local {
                out.push_str("% Login invalid\n\n");
                s.state = if s.vty && user.is_some() && sim.consoles.iter().any(|c| c.remote.as_ref().map_or(false, |r| r.proto == "ssh" && r.sess.dev == s.dev)) { SState::LoginPass { user, tries: tries + 1 } } else { SState::LoginUser };
            } else {
                s.state = SState::LoginPass { user, tries: tries + 1 };
            }
        }
        SState::EnablePass { tries } => {
            let d = sim.dev(s.dev);
            let ok = match (&d.cfg.enable_secret, &d.cfg.enable_password) { (Some(sec), _) => sec == line, (None, Some(p)) => p == line, _ => true };
            if ok { s.state = SState::Normal; s.mode = Mode::Priv; }
            else if tries + 1 >= 3 { s.state = SState::Normal; out.push_str("% Bad secrets\n\n"); }
            else { s.state = SState::EnablePass { tries: tries + 1 }; }
        }
        SState::Filename { action } => {
            s.state = SState::Normal;
            let name = line.trim();
            match action.as_str() {
                "copy-rs" => {
                    if !name.is_empty() && name != "running-config" { out.push_str("%Error opening tftp://255.255.255.255/x (Timed out)\n"); return; }
                    crate::cmds::load_startup_into_running(sim, s.dev, out);
                }
                _ => {
                    if !name.is_empty() && name != "startup-config" { out.push_str(&format!("%Error opening flash:{} (Permission denied)\n", name)); return; }
                    out.push_str("Building configuration...\n[OK]\n");
                    crate::cmds::save_startup(sim, s.dev);
                }
            }
        }
        SState::Confirm { action } => {
            s.state = SState::Normal;
            let yes = line.trim().is_empty() || line.trim().eq_ignore_ascii_case("y") || line.trim().eq_ignore_ascii_case("yes");
            if !yes { return; }
            match action.as_str() {
                "reload" => crate::cmds::reload(sim, s, out),
                "erase" => {
                    let d = sim.devm(s.dev);
                    d.startup = None;
                    out.push_str("[OK]\nErase of nvram: complete\n%SYS-7-NV_BLOCK_INIT: Initialized the geometry of nvram\n");
                }
                _ => {}
            }
        }
        SState::SaveQuestion => {
            let a = line.trim().to_ascii_lowercase();
            if a.starts_with('y') { out.push_str("Building configuration...\n[OK]\n"); crate::cmds::save_startup(sim, s.dev); s.state = SState::Confirm { action: "reload".into() }; }
            else if a.starts_with('n') { s.state = SState::Confirm { action: "reload".into() }; }
            else { out.push_str("% Please answer 'yes' or 'no'.\n"); }
        }
        SState::Modulus => {
            s.state = SState::Normal;
            let bits: u32 = if line.trim().is_empty() { 512 } else { match line.trim().parse() { Ok(b) => b, Err(_) => { out.push_str("% Invalid input\n"); return; } } };
            crate::cmds::gen_rsa(sim, s.dev, bits, out);
        }
        SState::Banner { kind, delim, mut text } => {
            if let Some(i) = line.find(delim) {
                text.push_str(&line[..i]);
                s.state = SState::Normal;
                crate::cmds::set_banner(sim, s.dev, &kind, &text);
            } else { if text.len() < 8192 { text.push_str(line); text.push('\n'); } s.state = SState::Banner { kind, delim, text }; }
        }
        SState::Normal => crate::cmds::exec_line(sim, s, line, out),
    }
}

pub fn console_prompt(sim: &Sim, id: usize) -> String {
    let c = &sim.consoles[id];
    if let Some(r) = &c.remote { if sim.exists(r.target) { return prompt(sim, &r.sess); } }
    if c.host { return crate::host::host_prompt(sim, id); }
    prompt(sim, &c.sess)
}
pub fn console_mode_char(sim: &Sim, id: usize) -> Option<char> {
    let c = &sim.consoles[id];
    let s = if let Some(r) = &c.remote { &r.sess } else if c.host { return None } else { &c.sess };
    if s.state != SState::Normal { return None; }
    Some(s.mode.key())
}
pub fn password_flag(sim: &Sim, id: usize) -> bool {
    let c = &sim.consoles[id];
    let s = if let Some(r) = &c.remote { &r.sess } else { &c.sess };
    matches!(s.state, SState::LoginPass { .. } | SState::EnablePass { .. })
}
