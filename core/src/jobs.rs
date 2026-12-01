// Long-running console activities driven by simulated time: ping, traceroute, SSH/Telnet
// connection attempts and the DHCP client's retries.
use crate::net::*;
use crate::sim::*;
use crate::util::*;

#[derive(Clone, PartialEq)]
pub enum Style { Ios, Win }

#[derive(Clone)]
pub enum JobKind {
    Ping { style: Style, dst: u32, count: u32, sent: u32, ok: u32, recv_any: u32, size: u32, timeout: u64, seq: u16, sent_at: u64, waiting: bool, rtts: Vec<u64>, src: Option<u32>, forever: bool },
    Trace { style: Style, dst: u32, ttl: u8, probe: u8, sent_at: u64, waiting: bool, line: String, hop_ip: Option<u32>, done: bool, seq: u16 },
    Connect { proto: String, dst: u32, user: Option<String>, conn: u32, sent_at: u64 },
    Dhcp { tries: u32 },
}
#[derive(Clone)]
pub struct Job { pub id: u64, pub owner: usize, pub origin: usize, pub silent: bool, pub kind: JobKind, pub gen: u64 }

fn out(sim: &mut Sim, j: &Job, s: &str) { if !j.silent && sim.exists(j.owner) { sim.consoles[j.owner].write(s); } }
fn job_idx(sim: &Sim, id: u64) -> Option<usize> { sim.jobs.iter().position(|j| j.id == id) }
pub fn busy(sim: &Sim, owner: usize) -> bool { sim.jobs.iter().any(|j| j.owner == owner && !j.silent && !matches!(j.kind, JobKind::Dhcp { .. })) }

fn new_job(sim: &mut Sim, owner: usize, origin: usize, kind: JobKind) -> u64 {
    let id = sim.next_job; sim.next_job += 1;
    sim.jobs.push(Job { id, owner, origin, silent: false, kind, gen: 0 });
    id
}
fn arm(sim: &mut Sim, id: u64, delay: u64) {
    if let Some(i) = job_idx(sim, id) { sim.jobs[i].gen += 1; let g = sim.jobs[i].gen; sim.schedule(delay, EvKind::JobTimer { job: id * 1_000_000 + g }); }
}

// ---------------- ping ----------------
pub fn start_ping(sim: &mut Sim, owner: usize, origin: usize, dst: u32, count: u32, size: u32, timeout_s: u64, src: Option<u32>, style: Style, forever: bool) -> u64 {
    let id = new_job(sim, owner, origin, JobKind::Ping { style: style.clone(), dst, count, sent: 0, ok: 0, recv_any: 0, size, timeout: timeout_s * SEC, seq: 0, sent_at: 0, waiting: false, rtts: vec![], src, forever });
    let j = sim.jobs.last().unwrap().clone();
    match style {
        Style::Ios => out(sim, &j, &format!("Type escape sequence to abort.\nSending {}, {}-byte ICMP Echos to {}, timeout is {} seconds:\n", count, size, ip_str(dst), timeout_s)),
        Style::Win => out(sim, &j, &format!("\nPinging {} with {} bytes of data:\n\n", ip_str(dst), size)),
    }
    ping_send(sim, id);
    id
}
fn ping_send(sim: &mut Sim, id: u64) {
    let Some(i) = job_idx(sim, id) else { return };
    let now = sim.now;
    let (origin, dst, seq, src, timeout, style) = {
        let j = &mut sim.jobs[i];
        let JobKind::Ping { sent, seq, sent_at, waiting, dst, src, timeout, style, .. } = &mut j.kind else { return };
        *sent += 1; *seq = seq.wrapping_add(1); *sent_at = now; *waiting = true;
        (j.origin, *dst, *seq, *src, *timeout, style.clone())
    };
    let host = sim.dev(origin).kind.is_host();
    // loopback: always answers locally
    if dst >> 24 == 127 { ping_result(sim, id, 0, dst, if host { 128 } else { 255 }); return; }
    // a host with no usable route fails immediately, like Windows
    if host && crate::l3::lookup(sim, origin, dst).is_none() && sim.dev(origin).owns_ip(dst).is_none() {
        let j = sim.jobs[i].clone();
        if style == Style::Win { out(sim, &j, "PING: transmit failed. General failure. \n"); }
        if let JobKind::Ping { waiting, recv_any, .. } = &mut sim.jobs[i].kind { *waiting = false; let _ = recv_any; }
        arm(sim, id, SEC);
        return;
    }
    let ttl = if host { 128 } else { 255 };
    crate::l3::originate(sim, origin, src, dst, ttl, L4::Icmp(Icmp::EchoReq { id: id as u16, seq }));
    arm(sim, id, timeout);
}
fn ping_result(sim: &mut Sim, id: u64, kind: u8, from: u32, ttl: u8) {
    // kind: 0 reply, 1 unreachable, 2 ttl expired, 3 timeout
    let Some(i) = job_idx(sim, id) else { return };
    let now = sim.now;
    let j = sim.jobs[i].clone();
    let JobKind::Ping { style, dst, sent_at, waiting, size, .. } = &j.kind else { return };
    if !*waiting { return; }
    let rtt = now.saturating_sub(*sent_at);
    let ms = rtt / 1000;
    let text = match (style, kind) {
        (Style::Ios, 0) => "!".to_string(),
        (Style::Ios, 1) => "U".to_string(),
        (Style::Ios, _) => ".".to_string(),
        (Style::Win, 0) => format!("Reply from {}: bytes={} {} TTL={}\n", ip_str(*dst), size, if ms < 1 { "time<1ms".to_string() } else { format!("time={}ms", ms) }, ttl),
        (Style::Win, 1) => format!("Reply from {}: Destination host unreachable.\n", ip_str(from)),
        (Style::Win, 2) => format!("Reply from {}: TTL expired in transit.\n", ip_str(from)),
        (Style::Win, _) => "Request timed out.\n".to_string(),
    };
    out(sim, &j, &text);
    let win = *style == Style::Win;
    if let JobKind::Ping { ok, recv_any, waiting, rtts, .. } = &mut sim.jobs[i].kind {
        *waiting = false;
        if kind == 0 { *ok += 1; if rtts.len() < 10_000 { rtts.push(ms); } }
        if kind == 0 || (win && (kind == 1 || kind == 2)) { *recv_any += 1; }
    }
    // next probe: IOS immediately after a reply, Windows one second after the previous send
    let delay = if win { (SEC).saturating_sub(rtt).max(if kind == 3 { 0 } else { 1 }) } else { 1 };
    arm(sim, id, delay);
}
fn ping_next_or_finish(sim: &mut Sim, id: u64) {
    let Some(i) = job_idx(sim, id) else { return };
    let j = sim.jobs[i].clone();
    let JobKind::Ping { count, sent, forever, .. } = &j.kind else { return };
    if *forever || sent < count { ping_send(sim, id); } else { ping_finish(sim, id); }
}
pub fn ping_finish(sim: &mut Sim, id: u64) {
    let Some(i) = job_idx(sim, id) else { return };
    let j = sim.jobs.remove(i);
    let JobKind::Ping { style, dst, sent, ok, recv_any, rtts, .. } = &j.kind else { return };
    let (mn, mx, avg) = if rtts.is_empty() { (0, 0, 0) } else { (*rtts.iter().min().unwrap(), *rtts.iter().max().unwrap(), rtts.iter().sum::<u64>() / rtts.len() as u64) };
    match style {
        Style::Ios => {
            let pct = if *sent == 0 { 0 } else { ok * 100 / sent };
            if *ok > 0 { out(sim, &j, &format!("\nSuccess rate is {} percent ({}/{}), round-trip min/avg/max = {}/{}/{} ms\n", pct, ok, sent, mn, avg, mx)); }
            else { out(sim, &j, &format!("\nSuccess rate is {} percent ({}/{})\n", pct, ok, sent)); }
        }
        Style::Win => {
            let lost = sent - recv_any;
            let pct = if *sent == 0 { 0 } else { lost * 100 / sent };
            let mut s = format!("\nPing statistics for {}:\n    Packets: Sent = {}, Received = {}, Lost = {} ({}% loss),\n", ip_str(*dst), sent, recv_any, lost, pct);
            if !rtts.is_empty() { s.push_str(&format!("Approximate round trip times in milli-seconds:\n    Minimum = {}ms, Maximum = {}ms, Average = {}ms\n", mn, mx, avg)); }
            out(sim, &j, &s);
        }
    }
}

// ---------------- traceroute ----------------
pub fn start_trace(sim: &mut Sim, owner: usize, origin: usize, dst: u32, style: Style) -> u64 {
    let id = new_job(sim, owner, origin, JobKind::Trace { style: style.clone(), dst, ttl: 1, probe: 0, sent_at: 0, waiting: false, line: String::new(), hop_ip: None, done: false, seq: 0 });
    let j = sim.jobs.last().unwrap().clone();
    match style {
        Style::Win => out(sim, &j, &format!("\nTracing route to {} over a maximum of 30 hops: \n\n", ip_str(dst))),
        Style::Ios => out(sim, &j, &format!("Type escape sequence to abort.\nTracing the route to {}\n\n", ip_str(dst))),
    }
    trace_send(sim, id);
    id
}
fn trace_send(sim: &mut Sim, id: u64) {
    let Some(i) = job_idx(sim, id) else { return };
    let now = sim.now;
    let (origin, dst, ttl, seq) = {
        let j = &mut sim.jobs[i];
        let JobKind::Trace { dst, ttl, probe, sent_at, waiting, seq, .. } = &mut j.kind else { return };
        *probe += 1; *sent_at = now; *waiting = true; *seq = seq.wrapping_add(1);
        (j.origin, *dst, *ttl, *seq)
    };
    crate::l3::originate(sim, origin, None, dst, ttl, L4::Icmp(Icmp::EchoReq { id: id as u16, seq }));
    arm(sim, id, 3 * SEC);
}
fn trace_result(sim: &mut Sim, id: u64, from: Option<u32>, reached: bool) {
    let Some(i) = job_idx(sim, id) else { return };
    let now = sim.now;
    let (text, finish_hop, style) = {
        let j = &mut sim.jobs[i];
        let JobKind::Trace { style, ttl, probe, sent_at, waiting, line, hop_ip, done, .. } = &mut j.kind else { return };
        if !*waiting { return; }
        *waiting = false;
        let ms = now.saturating_sub(*sent_at) / 1000;
        if *probe == 1 { *line = match style { Style::Win => format!("{:>3}   ", ttl), Style::Ios => format!("{:>3}   ", ttl) }; }
        if reached { *done = true; }
        if let Some(f) = from { hop_ip.get_or_insert(f); }
        match (style.clone(), from) {
            (Style::Win, Some(_)) => line.push_str(&pad(&format!("{} ms", ms), 10)),
            (Style::Win, None) => line.push_str(&pad("*", 10)),
            (Style::Ios, Some(f)) => { if *probe == 1 { line.push_str(&format!("{} ", ip_str(f))); } line.push_str(&format!("{} msec ", ms)); }
            (Style::Ios, None) => line.push_str("*    "),
        }
        let fin = *probe >= 3;
        if fin {
            let tail = match (style.clone(), *hop_ip) {
                (Style::Win, Some(h)) => format!("{}\n", ip_str(h)),
                (Style::Win, None) => "Request timed out.\n".to_string(),
                (Style::Ios, _) => "\n".to_string(),
            };
            let s = format!("{}{}", line.trim_end_matches(' ').to_string() + if matches!(style, Style::Win) { " " } else { "" }, tail);
            *probe = 0; *hop_ip = None; line.clear();
            (Some(s), true, style.clone())
        } else { (None, false, style.clone()) }
    };
    let j = sim.jobs[i].clone();
    if let Some(t) = text { out(sim, &j, &if style == Style::Win { t.replace("  \n", " \n") } else { t }); }
    let (done, ttl) = match &sim.jobs[i].kind { JobKind::Trace { done, ttl, .. } => (*done, *ttl), _ => return };
    if finish_hop {
        if done || ttl >= 30 {
            let j = sim.jobs.remove(i);
            if style == Style::Win { out(sim, &j, "\nTrace complete.\n"); }
            return;
        }
        if let JobKind::Trace { ttl, .. } = &mut sim.jobs[i].kind { *ttl += 1; }
    }
    arm(sim, id, 1);
}

// ---------------- SSH / Telnet ----------------
pub fn start_connect(sim: &mut Sim, owner: usize, origin: usize, proto: &str, dst: u32, user: Option<String>) {
    let conn = (sim.rng.next() & 0xffff) as u32;
    let id = new_job(sim, owner, origin, JobKind::Connect { proto: proto.into(), dst, user, conn, sent_at: sim.now });
    let j = sim.jobs.last().unwrap().clone();
    if proto == "telnet" { out(sim, &j, &format!("Trying {} ...", ip_str(dst))); }
    let dport = if proto == "ssh" { 22 } else { 23 };
    let sport = 1025 + (conn as u16 % 30000);
    crate::l3::originate(sim, origin, None, dst, if sim.dev(origin).kind.is_host() { 128 } else { 255 }, L4::Tcp(Tcp { sport, dport, flags: SYN, conn, data: String::new() }));
    arm(sim, id, 10 * SEC);
}

// ---------------- DHCP client ----------------
pub fn start_dhcp(sim: &mut Sim, d: usize) {
    sim.jobs.retain(|j| !(j.origin == d && matches!(j.kind, JobKind::Dhcp { .. })));
    let id = new_job(sim, d, d, JobKind::Dhcp { tries: 1 });
    if let Some(i) = job_idx(sim, id) { sim.jobs[i].silent = true; }
    arm(sim, id, 3 * SEC);
}
pub fn stop_dhcp(sim: &mut Sim, d: usize) { sim.jobs.retain(|j| !(j.origin == d && matches!(j.kind, JobKind::Dhcp { .. }))); }

// ---------------- dispatch ----------------
pub fn job_timer(sim: &mut Sim, key: u64) {
    let id = key / 1_000_000;
    let gen = key % 1_000_000;
    let Some(i) = job_idx(sim, id) else { return };
    if sim.jobs[i].gen != gen { return; }
    let j = sim.jobs[i].clone();
    match &j.kind {
        JobKind::Ping { waiting, .. } => { if *waiting { ping_result(sim, id, 3, 0, 0); } else { ping_next_or_finish(sim, id); } }
        JobKind::Trace { waiting, .. } => { if *waiting { trace_result(sim, id, None, false); } else { trace_send(sim, id); } }
        JobKind::Connect { proto, .. } => {
            sim.jobs.remove(i);
            let msg = if proto == "telnet" { "\n% Connection timed out; remote host not responding\n" } else { "\n% Connection timed out; remote host not responding\n" };
            out(sim, &j, msg);
        }
        JobKind::Dhcp { tries } => {
            let d = j.origin;
            if *tries >= 3 {
                sim.jobs.remove(i);
                let a = 0xA9FE0000 | ((sim.rng.next() & 0xfeff) as u32 + 0x100);
                let dm = sim.devm(d);
                if dm.host.dhcp && dm.host.ip == 0 {
                    dm.host.ip = a; dm.host.mask = 0xffff0000; dm.host.gw = 0; dm.host.dns = 0;
                    dm.host.dhcp_status = "DHCP failed. APIPA is being used.".into();
                }
            } else {
                if let JobKind::Dhcp { tries } = &mut sim.jobs[i].kind { *tries += 1; }
                crate::l3::dhcp_send(sim, d, 1, 0, 0);
                arm(sim, id, 3 * SEC);
            }
        }
    }
}

// ICMP messages arriving at device d (replies to our pings/traceroutes).
pub fn icmp_in(sim: &mut Sim, d: usize, ip: Ipv4) {
    let (jid, kind, from) = match &ip.l4 {
        L4::Icmp(Icmp::EchoRep { id, .. }) => (*id, 0u8, ip.src),
        L4::Icmp(Icmp::Unreach { orig, .. }) => match &orig.l4 { L4::Icmp(Icmp::EchoReq { id, .. }) => (*id, 1, ip.src), _ => return },
        L4::Icmp(Icmp::TimeExceeded { orig }) => match &orig.l4 { L4::Icmp(Icmp::EchoReq { id, .. }) => (*id, 2, ip.src), _ => return },
        _ => return,
    };
    let Some(j) = sim.jobs.iter().find(|j| j.origin == d && (j.id as u16) == jid).cloned() else { return };
    match &j.kind {
        JobKind::Ping { .. } => ping_result(sim, j.id, kind, from, ip.ttl),
        JobKind::Trace { dst, .. } => {
            let reached = kind == 0 && from == *dst;
            if kind == 1 { trace_result(sim, j.id, Some(from), true); } else { trace_result(sim, j.id, Some(from), reached); }
        }
        _ => {}
    }
}
pub fn no_route(_sim: &mut Sim, _d: usize, _id: u16, _seq: u16) {}

pub fn tcp_in(sim: &mut Sim, d: usize, from: u32, t: Tcp) {
    let Some(i) = sim.jobs.iter().position(|j| j.origin == d && matches!(&j.kind, JobKind::Connect { conn, .. } if *conn == t.conn)) else { return };
    let j = sim.jobs.remove(i);
    let JobKind::Connect { proto, user, .. } = &j.kind else { return };
    if t.flags & RST != 0 {
        out(sim, &j, "\n% Connection refused by remote host\n");
        return;
    }
    let Some(target) = sim.devs.iter().flatten().find(|x| x.owns_ip(from).is_some()).map(|x| x.id) else { return };
    if proto == "telnet" { out(sim, &j, "Open\n"); }
    crate::cli::open_remote(sim, j.owner, target, proto, user.clone(), from);
}

pub fn cancel(sim: &mut Sim, owner: usize) {
    let ids: Vec<u64> = sim.jobs.iter().filter(|j| j.owner == owner && !matches!(j.kind, JobKind::Dhcp { .. })).map(|j| j.id).collect();
    for id in ids {
        let Some(i) = job_idx(sim, id) else { continue };
        match sim.jobs[i].kind.clone() {
            JobKind::Ping { style, .. } => {
                if style == Style::Win { let j = sim.jobs[i].clone(); out(sim, &j, "Control-C\n^C\n"); }
                ping_finish(sim, id);
            }
            _ => { sim.jobs.remove(i); }
        }
    }
}

// Ping inside a cloned simulator for graders: returns (replies, lost).
pub fn reach(sim: &Sim, from: usize, dst: u32) -> (u32, u32) {
    let mut s = sim.clone();
    s.capture = false;
    s.quiet = true;
    reach_on(&mut s, from, dst)
}
// Like reach, but first sends one warm-up ping so ARP along the path is resolved (a student would ping twice).
pub fn reach_warm(sim: &Sim, from: usize, dst: u32) -> (u32, u32) {
    let mut s = sim.clone();
    s.capture = false;
    s.quiet = true;
    let first = reach_on(&mut s, from, dst);
    if first.0 > 0 && first.1 == 0 { return first; }
    reach_on(&mut s, from, dst)
}
fn reach_on(s: &mut Sim, from: usize, dst: u32) -> (u32, u32) {
    let host = s.dev(from).kind.is_host();
    let id = start_ping(s, from, from, dst, if host { 4 } else { 5 }, 32, 2, None, if host { Style::Win } else { Style::Ios }, false);
    if let Some(i) = job_idx(s, id) { s.jobs[i].silent = true; }
    let mut last = (0, 0);
    for _ in 0..20 {
        let t = s.now + SEC;
        s.run_until(t);
        match s.jobs.iter().find(|j| j.id == id) {
            Some(Job { kind: JobKind::Ping { ok, sent, .. }, .. }) => last = (*ok, sent - ok),
            _ => break,
        }
    }
    last
}
