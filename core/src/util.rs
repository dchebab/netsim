// Small shared helpers: MAC/IP formatting and parsing, masks, VLAN lists, JSON strings.

pub type Mac = [u8; 6];
pub const BCAST: Mac = [0xff; 6];

pub fn mac_dotted(m: &Mac) -> String {
    format!("{:02x}{:02x}.{:02x}{:02x}.{:02x}{:02x}", m[0], m[1], m[2], m[3], m[4], m[5])
}
pub fn mac_dotted_upper(m: &Mac) -> String {
    format!("{:02X}{:02X}.{:02X}{:02X}.{:02X}{:02X}", m[0], m[1], m[2], m[3], m[4], m[5])
}
pub fn mac_dashed(m: &Mac) -> String {
    format!("{:02x}-{:02x}-{:02x}-{:02x}-{:02x}-{:02x}", m[0], m[1], m[2], m[3], m[4], m[5])
}
pub fn parse_mac(s: &str) -> Option<Mac> {
    let hex: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    let sep_ok = s.chars().all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':' || c == '-');
    if hex.len() != 12 || !sep_ok { return None; }
    let mut m = [0u8; 6];
    for i in 0..6 { m[i] = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?; }
    Some(m)
}

pub fn ip_str(ip: u32) -> String {
    format!("{}.{}.{}.{}", ip >> 24, (ip >> 16) & 255, (ip >> 8) & 255, ip & 255)
}
pub fn parse_ip(s: &str) -> Option<u32> {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 4 { return None; }
    let mut v: u32 = 0;
    for p in parts {
        if p.is_empty() || p.len() > 3 || !p.chars().all(|c| c.is_ascii_digit()) { return None; }
        let n: u32 = p.parse().ok()?;
        if n > 255 { return None; }
        v = (v << 8) | n;
    }
    Some(v)
}
pub fn mask_len(mask: u32) -> Option<u8> {
    let l = mask.leading_ones();
    if mask.checked_shl(l).unwrap_or(0) != 0 { return None; }
    Some(l as u8)
}
pub fn len_mask(len: u8) -> u32 {
    if len == 0 { 0 } else { u32::MAX << (32 - len as u32) }
}
pub fn classful_mask(ip: u32) -> u32 {
    let first = ip >> 24;
    if first < 128 { 0xff000000 } else if first < 192 { 0xffff0000 } else { 0xffffff00 }
}
pub fn net_of(ip: u32, mask: u32) -> u32 { ip & mask }

// A set of VLAN ids 1-4094 stored as a bitmap.
#[derive(Clone, PartialEq)]
pub struct VlanSet(pub Vec<u64>);
impl VlanSet {
    pub fn all() -> Self { let mut s = VlanSet(vec![0; 65]); for v in 1..=4094 { s.insert(v); } s }
    pub fn none() -> Self { VlanSet(vec![0; 65]) }
    pub fn contains(&self, v: u16) -> bool { (self.0[(v / 64) as usize] >> (v % 64)) & 1 == 1 }
    pub fn insert(&mut self, v: u16) { self.0[(v / 64) as usize] |= 1 << (v % 64); }
    pub fn remove(&mut self, v: u16) { self.0[(v / 64) as usize] &= !(1u64 << (v % 64)); }
    pub fn is_all(&self) -> bool { (1..=4094).all(|v| self.contains(v)) }
    pub fn iter(&self) -> impl Iterator<Item = u16> + '_ { (1..=4094u16).filter(move |v| self.contains(*v)) }
    // IOS style "1-5,10,20-30"
    pub fn to_ranges(&self) -> String { ranges_str(&self.iter().collect::<Vec<_>>()) }
}
pub fn ranges_str(v: &[u16]) -> String {
    let mut out: Vec<String> = vec![];
    let mut i = 0;
    while i < v.len() {
        let start = v[i];
        let mut end = start;
        while i + 1 < v.len() && v[i + 1] == end + 1 { i += 1; end = v[i]; }
        out.push(if start == end { start.to_string() } else { format!("{}-{}", start, end) });
        i += 1;
    }
    out.join(",")
}
// Parse "10,20,30-40". Returns None on any bad piece or value outside lo..=hi.
pub fn parse_list(s: &str, lo: u32, hi: u32) -> Option<Vec<u32>> {
    let mut out = vec![];
    for piece in s.split(',') {
        let piece = piece.trim();
        if piece.is_empty() { return None; }
        if let Some((a, b)) = piece.split_once('-') {
            let a: u32 = a.trim().parse().ok()?;
            let b: u32 = b.trim().parse().ok()?;
            if a < lo || b > hi || a > b { return None; }
            for x in a..=b { out.push(x); }
            if out.len() > 100_000 { return None; }
        } else {
            let a: u32 = piece.parse().ok()?;
            if a < lo || a > hi { return None; }
            out.push(a);
            if out.len() > 100_000 { return None; }
        }
    }
    Some(out)
}

pub fn json_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub fn pad(s: &str, w: usize) -> String {
    let mut o = s.to_string();
    while o.chars().count() < w { o.push(' '); }
    o
}
pub fn rpad_num(n: impl ToString, w: usize) -> String {
    let s = n.to_string();
    let mut o = String::new();
    while o.len() + s.len() < w { o.push(' '); }
    o + &s
}

// Deterministic pseudo-random generator (xorshift) so runs are reproducible.
#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        self.0 = x;
        x
    }
}

// Cisco type 7 "encryption" (reversible obfuscation) used by service password-encryption.
const XLAT: &[u8] = b"dsfd;kfoA,.iyewrkldJKDHSUBsgvca69834ncxv9873254k;fg87";
pub fn type7(plain: &str, seed: u8) -> String {
    let seed = (seed % 16) as usize;
    let mut o = format!("{:02}", seed);
    for (i, b) in plain.bytes().enumerate() {
        o.push_str(&format!("{:02X}", b ^ XLAT[(seed + i) % XLAT.len()]));
    }
    o
}
// Fake but stable "hash" display for enable secret / username secret (type 5 look).
pub fn fake_md5crypt(plain: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in plain.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
    const AL: &[u8] = b"./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let mut s = String::new();
    let mut x = h;
    for i in 0..26 {
        if i == 4 { x = x.wrapping_mul(0x9E3779B97F4A7C15) ^ h; }
        s.push(AL[(x % 64) as usize] as char);
        x /= 64;
        if x == 0 { x = h.rotate_left(i as u32 + 7) | 1; }
    }
    format!("$1${}${}", &s[..4], &s[4..])
}
