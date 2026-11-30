//! Lenient JSON for D2R's UI layouts, port of tools/ljson.py (// comments, trailing
//! commas). Objects keep key order; numbers are Int when the token is a plain integer,
//! else Raw (the token text). `dumps` writes the same bytes as the Python version.

use super::table::Res;

#[derive(Clone, Debug, PartialEq)]
pub enum V {
    Null,
    Bool(bool),
    Int(i64),
    Raw(String),
    Str(String),
    Arr(Vec<V>),
    Obj(Vec<(String, V)>),
}

impl V {
    pub fn obj(pairs: &[(&str, V)]) -> V {
        V::Obj(pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect())
    }
    pub fn get(&self, k: &str) -> Option<&V> {
        match self {
            V::Obj(p) => p.iter().find(|(n, _)| n == k).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn get_mut(&mut self, k: &str) -> Option<&mut V> {
        match self {
            V::Obj(p) => p.iter_mut().find(|(n, _)| n == k).map(|(_, v)| v),
            _ => None,
        }
    }
    /// Python `d[k] = v`: replaces in place or appends.
    pub fn set(&mut self, k: &str, v: V) {
        if let V::Obj(p) = self {
            match p.iter_mut().find(|(n, _)| n == k) {
                Some(e) => e.1 = v,
                None => p.push((k.to_string(), v)),
            }
        }
    }
    pub fn remove(&mut self, k: &str) {
        if let V::Obj(p) = self {
            p.retain(|(n, _)| n != k);
        }
    }
    pub fn is_obj(&self) -> bool {
        matches!(self, V::Obj(_))
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            V::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_int(&self) -> Option<i64> {
        match self {
            V::Int(i) => Some(*i),
            _ => None,
        }
    }
    /// Truthiness the way the Python port tests it (`if x:`).
    pub fn truthy(&self) -> bool {
        match self {
            V::Null => false,
            V::Bool(b) => *b,
            V::Int(i) => *i != 0,
            V::Raw(_) => true,
            V::Str(s) => !s.is_empty(),
            V::Arr(a) => !a.is_empty(),
            V::Obj(p) => !p.is_empty(),
        }
    }
}

pub fn loads(text: &str) -> Res<V> {
    let t: Vec<char> = text.strip_prefix('\u{feff}').unwrap_or(text).chars().collect();
    let mut p = P { t: &t, i: 0 };
    let v = p.value()?;
    p.ws()?;
    if p.i != t.len() {
        return Err(format!("json: trailing data at {}", p.i));
    }
    Ok(v)
}

struct P<'a> {
    t: &'a [char],
    i: usize,
}

impl P<'_> {
    fn starts(&self, s: &str) -> bool {
        s.chars().enumerate().all(|(k, c)| self.t.get(self.i + k) == Some(&c))
    }
    fn at(&self) -> Res<char> {
        self.t.get(self.i).copied().ok_or_else(|| "json: unexpected end".to_string())
    }
    fn err(&self, what: &str) -> String {
        format!("json: {what} at {}", self.i)
    }
    fn ws(&mut self) -> Res<()> {
        while self.i < self.t.len() {
            let c = self.t[self.i];
            if matches!(c, ' ' | '\t' | '\r' | '\n') {
                self.i += 1;
            } else if self.starts("//") {
                match self.t[self.i..].iter().position(|&c| c == '\n') {
                    Some(j) => self.i += j + 1,
                    None => self.i = self.t.len(),
                }
            } else if self.starts("/*") {
                let mut j = self.i + 2;
                loop {
                    if j + 1 >= self.t.len() {
                        return Err("json: unclosed comment".into());
                    }
                    if self.t[j] == '*' && self.t[j + 1] == '/' {
                        break;
                    }
                    j += 1;
                }
                self.i = j + 2;
            } else {
                break;
            }
        }
        Ok(())
    }
    fn value(&mut self) -> Res<V> {
        self.ws()?;
        let c = self.at()?;
        if c == '{' {
            self.i += 1;
            let mut out = V::Obj(Vec::new());
            loop {
                self.ws()?;
                if self.at()? == '}' {
                    self.i += 1;
                    return Ok(out);
                }
                if self.at()? != '"' {
                    return Err(self.err("expected key"));
                }
                let k = self.string()?;
                self.ws()?;
                if self.at()? != ':' {
                    return Err(self.err("expected ':'"));
                }
                self.i += 1;
                let v = self.value()?;
                out.set(&k, v);
                self.ws()?;
                match self.at()? {
                    ',' => self.i += 1,
                    '}' => {}
                    _ => return Err(self.err("expected ',' or '}'")),
                }
            }
        }
        if c == '[' {
            self.i += 1;
            let mut out = Vec::new();
            loop {
                self.ws()?;
                if self.at()? == ']' {
                    self.i += 1;
                    return Ok(V::Arr(out));
                }
                out.push(self.value()?);
                self.ws()?;
                match self.at()? {
                    ',' => self.i += 1,
                    ']' => {}
                    _ => return Err(self.err("expected ',' or ']'")),
                }
            }
        }
        if c == '"' {
            return Ok(V::Str(self.string()?));
        }
        for (w, v) in [("true", V::Bool(true)), ("false", V::Bool(false)), ("null", V::Null)] {
            if self.starts(w) {
                self.i += w.len();
                return Ok(v);
            }
        }
        let mut j = self.i;
        while j < self.t.len() && "+-0123456789.eE".contains(self.t[j]) {
            j += 1;
        }
        if j == self.i {
            return Err(self.err(&format!("unexpected {c:?}")));
        }
        let tok: String = self.t[self.i..j].iter().collect();
        self.i = j;
        let digits = tok.strip_prefix('-').unwrap_or(&tok);
        if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
            if let Ok(n) = tok.parse::<i64>() {
                return Ok(V::Int(n));
            }
        }
        Ok(V::Raw(tok))
    }
    fn hex4(&self, at: usize) -> Res<u32> {
        let s: String = self.t.get(at..at + 4).ok_or("json: bad \\u escape")?.iter().collect();
        u32::from_str_radix(&s, 16).map_err(|_| "json: bad \\u escape".to_string())
    }
    fn string(&mut self) -> Res<String> {
        self.i += 1;
        let mut out = String::new();
        loop {
            let c = self.at()?;
            if c == '"' {
                self.i += 1;
                return Ok(out);
            }
            if c == '\\' {
                self.i += 1;
                let e = self.at()?;
                self.i += 1;
                if e == 'u' {
                    let mut cp = self.hex4(self.i)?;
                    self.i += 4;
                    if (0xD800..0xDC00).contains(&cp) && self.starts("\\u") {
                        let lo = self.hex4(self.i + 2)?;
                        if (0xDC00..0xE000).contains(&lo) {
                            cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                            self.i += 6;
                        }
                    }
                    out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                } else {
                    out.push(match e {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        'b' => '\u{8}',
                        'f' => '\u{c}',
                        o => o,
                    });
                }
            } else {
                out.push(c);
                self.i += 1;
            }
        }
    }
}

fn put_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn dump(v: &V, ind: usize, out: &mut String) {
    match v {
        V::Null => out.push_str("null"),
        V::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        V::Int(i) => out.push_str(&i.to_string()),
        V::Raw(s) => out.push_str(s),
        V::Str(s) => put_str(s, out),
        V::Obj(p) => {
            if p.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            let pad = "    ".repeat(ind + 1);
            for (n, (k, x)) in p.iter().enumerate() {
                out.push_str(&pad);
                put_str(k, out);
                out.push_str(": ");
                dump(x, ind + 1, out);
                out.push_str(if n + 1 < p.len() { ",\n" } else { "\n" });
            }
            out.push_str(&"    ".repeat(ind));
            out.push('}');
        }
        V::Arr(a) => {
            if a.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            let pad = "    ".repeat(ind + 1);
            for (n, x) in a.iter().enumerate() {
                out.push_str(&pad);
                dump(x, ind + 1, out);
                out.push_str(if n + 1 < a.len() { ",\n" } else { "\n" });
            }
            out.push_str(&"    ".repeat(ind));
            out.push(']');
        }
    }
}

pub fn dumps(v: &V) -> String {
    let mut out = String::new();
    dump(v, 0, &mut out);
    out.push('\n');
    out
}
