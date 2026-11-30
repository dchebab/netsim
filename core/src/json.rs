// Minimal JSON reader (enough for host settings and save files).
#[derive(Clone, Debug)]
pub enum J { Null, Bool(bool), Num(f64), Str(String), Arr(Vec<J>), Obj(Vec<(String, J)>) }
impl J {
    pub fn get(&self, k: &str) -> Option<&J> { if let J::Obj(v) = self { v.iter().find(|x| x.0 == k).map(|x| &x.1) } else { None } }
    pub fn as_str(&self) -> Option<&str> { if let J::Str(s) = self { Some(s) } else { None } }
    pub fn as_f64(&self) -> Option<f64> { if let J::Num(n) = self { Some(*n) } else { None } }
    pub fn as_bool(&self) -> Option<bool> { if let J::Bool(b) = self { Some(*b) } else { None } }
    pub fn as_arr(&self) -> Option<&Vec<J>> { if let J::Arr(a) = self { Some(a) } else { None } }
}
pub fn parse(s: &str) -> Option<J> {
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    let v = val(&b, &mut i)?;
    ws(&b, &mut i);
    if i == b.len() { Some(v) } else { None }
}
fn ws(b: &[char], i: &mut usize) { while *i < b.len() && b[*i].is_whitespace() { *i += 1; } }
fn val(b: &[char], i: &mut usize) -> Option<J> {
    ws(b, i);
    match *b.get(*i)? {
        '{' => {
            *i += 1; let mut v = vec![];
            ws(b, i);
            if b.get(*i) == Some(&'}') { *i += 1; return Some(J::Obj(v)); }
            loop {
                ws(b, i);
                let J::Str(k) = string(b, i)? else { return None };
                ws(b, i);
                if b.get(*i) != Some(&':') { return None; }
                *i += 1;
                let x = val(b, i)?;
                v.push((k, x));
                ws(b, i);
                match b.get(*i)? { ',' => { *i += 1; } '}' => { *i += 1; return Some(J::Obj(v)); } _ => return None }
            }
        }
        '[' => {
            *i += 1; let mut v = vec![];
            ws(b, i);
            if b.get(*i) == Some(&']') { *i += 1; return Some(J::Arr(v)); }
            loop {
                v.push(val(b, i)?);
                ws(b, i);
                match b.get(*i)? { ',' => { *i += 1; } ']' => { *i += 1; return Some(J::Arr(v)); } _ => return None }
            }
        }
        '"' => string(b, i),
        't' => { *i += 4; Some(J::Bool(true)) }
        'f' => { *i += 5; Some(J::Bool(false)) }
        'n' => { *i += 4; Some(J::Null) }
        _ => {
            let st = *i;
            while *i < b.len() && (b[*i].is_ascii_digit() || "+-.eE".contains(b[*i])) { *i += 1; }
            b[st..*i].iter().collect::<String>().parse().ok().map(J::Num)
        }
    }
}
fn string(b: &[char], i: &mut usize) -> Option<J> {
    if b.get(*i) != Some(&'"') { return None; }
    *i += 1;
    let mut s = String::new();
    while *i < b.len() {
        let c = b[*i];
        *i += 1;
        match c {
            '"' => return Some(J::Str(s)),
            '\\' => {
                let e = *b.get(*i)?; *i += 1;
                match e {
                    'n' => s.push('\n'), 't' => s.push('\t'), 'r' => s.push('\r'), 'b' => s.push('\u{8}'), 'f' => s.push('\u{c}'),
                    'u' => { let h: String = b.get(*i..*i + 4)?.iter().collect(); *i += 4; s.push(char::from_u32(u32::from_str_radix(&h, 16).ok()?).unwrap_or('?')); }
                    x => s.push(x),
                }
            }
            c => s.push(c),
        }
    }
    None
}
