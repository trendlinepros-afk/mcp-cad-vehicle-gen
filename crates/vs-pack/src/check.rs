//! The game's pack rules (a port of the modding kit's check_pack.py).
//!
//! Reads a pack's zip bytes as hostile input, the way `tools/check_pack.py` does: the zip's own list first (caps,
//! names, no links or locked entries), every file's kind by its bytes, strict JSON (no NaN, no key twice, 64 deep at
//! most), the .glb's chunks and node tree, then `manifest.json` and each `machines/<id>.json` against its
//! `meshes/<id>.glb`. Errors, warnings and notes carry the Python's words (without its "WARNING" / "NOTE" prefixes) so
//! the two can be compared line by line.
//!
//! Beyond the Python (all as warnings, since the game loads the pack and leaves the part out): the `textures` block
//! (pictures in `textures/`, PNG / JPEG headers, power-of-two sides, sizes, liveries, materials), `steering_wheel`,
//! `ramps`, `winch`, `tiedowns`, more than 32 `UCX_` shapes a body and compressed-mesh glTF extensions.

use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};

/// The checker's findings on one pack.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Report {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
    pub summary: String,
}

impl Report {
    pub fn pass(&self) -> bool {
        self.errors.is_empty()
    }

    /// The lines `python3 check_pack.py <path>` prints for the same pack (the Python prints warnings and notes as
    /// it meets them; here they come grouped, so compare the two sorted).
    pub fn as_python(&self, path: &str) -> String {
        let mut out = String::new();
        for w in &self.warnings {
            out += &format!("WARNING {w}\n");
        }
        for n in &self.notes {
            out += &format!("NOTE {n}\n");
        }
        if !self.summary.is_empty() {
            out += &format!("{}\n", self.summary);
        }
        out += &format!("{path}: {}\n", if self.pass() { "PASS" } else { "FAIL" });
        for e in &self.errors {
            out += &format!("  - {e}\n");
        }
        out
    }
}

/// Check a pack's zip bytes.
pub fn check_zip(bytes: &[u8]) -> Report {
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ck = Ck::default();
        if let Err(e) = check(bytes, &mut ck) {
            ck.bad.push(e);
        }
        ck
    }));
    let ck = match run {
        Ok(ck) => ck,
        Err(p) => {
            let why = p
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            Ck {
                bad: vec![format!(
                    "check_pack couldn't check it (panic: {}): an internal error in check_pack, please report it",
                    first_chars(&why, 120)
                )],
                ..Ck::default()
            }
        }
    };
    Report {
        errors: ck.bad,
        warnings: ck.warn,
        notes: ck.note,
        summary: ck.summary.join("\n"),
    }
}

// ------------------------------------------------------------------------------------------------------------ limits

const MAX_ZIP: usize = 150 * 1024 * 1024;
const MAX_UNPACKED: u64 = 400 * 1024 * 1024;
const MAX_FILE: u64 = 150 * 1024 * 1024;
const MAX_FILES: usize = 512;
const MAX_SHEET: usize = 1024 * 1024;
const MAX_GLB: usize = 150 * 1024 * 1024;
const MAX_TEXT: usize = 1024 * 1024;
const MAX_BODIES: usize = 24;
const MAX_TRIS: i64 = 300_000;
const MAX_WHEELS: usize = 16;
/// A drawn track: shoes a side, triangles a shoe.
const MIN_LINKS: i64 = 12;
const MAX_LINKS: i64 = 120;
const MAX_LINK_TRIS: i64 = 600;
const MAX_NODES: usize = 4096;
const MAX_MESHES: usize = 1024;
const MAX_EXTENT_M: f64 = 25.0;
const MAX_COORD_M: f64 = 10_000.0;
const MAX_DEPTH: usize = 64;
const BIDI: &[char] = &[
    '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}',
    '\u{2069}', '\u{200e}', '\u{200f}', '\u{061c}', '\u{feff}',
];
const PLACES: &[&str] = &[
    "PIN_", "CYL_", "WHL_", "SEAT", "CAM_", "EXIT_", "LAMP_", "EDGE_", "COUPLER_", "AERO_",
    "THRUST_", "TRACK_", "HITCH_", "JACK_", "BED_", "TOW_", "FIFTH_", "STN_", "SPRAY_",
];
// textures (spec-sheet-reference.md, "textures": baked textures)
const MAX_PICTURE: usize = 48 * 1024 * 1024;
const MAX_PICTURE_MP: f64 = 120.0;
const MAX_LIVERIES: usize = 6;
const MAX_TEX_MATERIALS: usize = 16;
const MAX_UCX: usize = 32;

#[derive(Default)]
struct Ck {
    bad: Vec<String>,
    warn: Vec<String>,
    note: Vec<String>,
    summary: Vec<String>,
}

type Refuse = String;

// ------------------------------------------------------------------------------------------------------------ JSON

/// A JSON value as Python's json module gives it: ints and floats apart, objects in their order.
#[derive(Debug, Clone)]
enum J {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

static NULL: J = J::Null;
static EMPTY_OBJ: J = J::Obj(Vec::new());

impl J {
    fn get(&self, k: &str) -> Option<&J> {
        match self {
            J::Obj(v) => v.iter().find(|(a, _)| a == k).map(|(_, b)| b),
            _ => None,
        }
    }
    /// Python's `o.get(k)`: None when it's missing.
    fn g(&self, k: &str) -> &J {
        self.get(k).unwrap_or(&NULL)
    }
    /// Python's `o.get(k, default)`.
    fn g_or<'a>(&'a self, k: &str, d: &'a J) -> &'a J {
        self.get(k).unwrap_or(d)
    }
    fn has(&self, k: &str) -> bool {
        self.get(k).is_some()
    }
    fn obj(&self) -> Option<&[(String, J)]> {
        match self {
            J::Obj(v) => Some(v),
            _ => None,
        }
    }
    fn is_obj(&self) -> bool {
        matches!(self, J::Obj(_))
    }
    fn arr(&self) -> Option<&[J]> {
        match self {
            J::Arr(v) => Some(v),
            _ => None,
        }
    }
    fn s(&self) -> Option<&str> {
        match self {
            J::Str(s) => Some(s),
            _ => None,
        }
    }
    fn is_null(&self) -> bool {
        matches!(self, J::Null)
    }
    /// Python's `is_num`: an int or float, not a bool, finite.
    fn num(&self) -> Option<f64> {
        match self {
            J::Int(i) => Some(*i as f64),
            J::Float(f) if f.is_finite() => Some(*f),
            _ => None,
        }
    }
    /// `isinstance(v, int)` (a bool is one too, in Python).
    fn pyint(&self) -> Option<i64> {
        match self {
            J::Int(i) => Some(*i),
            J::Bool(b) => Some(*b as i64),
            _ => None,
        }
    }
    /// A number for Python's `==` (bools are 0 and 1).
    fn eqnum(&self) -> Option<f64> {
        match self {
            J::Int(i) => Some(*i as f64),
            J::Float(f) => Some(*f),
            J::Bool(b) => Some(*b as i64 as f64),
            _ => None,
        }
    }
    fn truthy(&self) -> bool {
        match self {
            J::Null => false,
            J::Bool(b) => *b,
            J::Int(i) => *i != 0,
            J::Float(f) => *f != 0.0,
            J::Str(s) => !s.is_empty(),
            J::Arr(a) => !a.is_empty(),
            J::Obj(o) => !o.is_empty(),
        }
    }
    fn eq_str(&self, s: &str) -> bool {
        self.s() == Some(s)
    }
}

/// Python's `==` on two JSON values.
fn py_eq(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Null, J::Null) => true,
        (J::Str(x), J::Str(y)) => x == y,
        (J::Arr(x), J::Arr(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| py_eq(p, q)),
        (J::Obj(x), J::Obj(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| b.get(k).is_some_and(|w| py_eq(v, w)))
        }
        _ => match (a.eqnum(), b.eqnum()) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        },
    }
}

fn py_repr_str(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::new();
    out.push(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == q => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || (0x7f..=0xa0).contains(&(c as u32)) || c == '\u{ad}' => {
                out.push_str(&format!("\\x{:02x}", c as u32))
            }
            c if BIDI.contains(&c) || c == '\u{2028}' || c == '\u{2029}' => {
                out.push_str(&format!("\\u{:04x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

fn py_float_repr(v: f64) -> String {
    if v.is_nan() {
        return "nan".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if v == 0.0 {
        return if v.is_sign_negative() {
            "-0.0".into()
        } else {
            "0.0".into()
        };
    }
    let a = v.abs();
    if !(1e-4..1e16).contains(&a) {
        let s = format!("{v:e}");
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let e: i32 = e.parse().unwrap_or(0);
        format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
    } else {
        let s = format!("{v}");
        if s.contains('.') {
            s
        } else {
            s + ".0"
        }
    }
}

/// Python's `repr()` of a JSON value.
fn py_repr(j: &J) -> String {
    match j {
        J::Null => "None".into(),
        J::Bool(b) => (if *b { "True" } else { "False" }).into(),
        J::Int(i) => i.to_string(),
        J::Float(f) => py_float_repr(*f),
        J::Str(s) => py_repr_str(s),
        J::Arr(a) => format!("[{}]", a.iter().map(py_repr).collect::<Vec<_>>().join(", ")),
        J::Obj(o) => format!(
            "{{{}}}",
            o.iter()
                .map(|(k, v)| format!("{}: {}", py_repr_str(k), py_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Python's `str()` of a JSON value (as an f-string puts it).
fn py_str(j: &J) -> String {
    match j {
        J::Str(s) => s.clone(),
        other => py_repr(other),
    }
}

fn first_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// `f"{n:,}"`.
fn commas(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// `f"{x:g}"`.
fn fmt_g(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if x == 0.0 {
        return if x.is_sign_negative() {
            "-0".into()
        } else {
            "0".into()
        };
    }
    let p = 6i32;
    let s = format!("{:.*e}", (p - 1) as usize, x);
    let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
    let e: i32 = e.parse().unwrap_or(0);
    let strip = |t: String| -> String {
        if t.contains('.') {
            t.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            t
        }
    };
    if (-4..p).contains(&e) {
        strip(format!("{:.*}", (p - 1 - e) as usize, x))
    } else {
        format!(
            "{}e{}{:02}",
            strip(m.to_string()),
            if e < 0 { '-' } else { '+' },
            e.abs()
        )
    }
}

/// A number as people write it: 5,000,000 not 5e+06; 0.05 as is.
fn nice(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        commas(x as i64)
    } else {
        fmt_g(x)
    }
}

/// How deep the brackets go, outside strings (so a deep file is refused before the parser recurses into it).
fn depth_of(text: &str) -> usize {
    let (mut d, mut most) = (0i64, 0i64);
    let (mut in_str, mut esc) = (false, false);
    for &ch in text.as_bytes() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == b'\\' {
                esc = true;
            } else if ch == b'"' {
                in_str = false;
            }
        } else if ch == b'"' {
            in_str = true;
        } else if ch == b'[' || ch == b'{' {
            d += 1;
            if d > most {
                most = d;
                if most > MAX_DEPTH as i64 {
                    return most as usize;
                }
            }
        } else if ch == b']' || ch == b'}' {
            d -= 1;
        }
    }
    most.max(0) as usize
}

enum PErr {
    /// A JSONDecodeError: its message and where (a byte offset, told as Python's characters).
    At(&'static str, usize),
    /// A ValueError from the hooks: its message alone.
    Plain(String),
}

/// Python's json.loads with the checker's hooks: no NaN / Infinity, no key twice, no float too big.
struct Parser<'a> {
    b: &'a [u8],
    src: &'a str,
}

impl<'a> Parser<'a> {
    fn ws(&self, mut i: usize) -> usize {
        while i < self.b.len() && matches!(self.b[i], b' ' | b'\t' | b'\n' | b'\r') {
            i += 1;
        }
        i
    }

    fn value(&self, i: usize, depth: usize) -> Result<(J, usize), PErr> {
        if depth > 512 {
            return Err(PErr::Plain("maximum recursion depth exceeded".into()));
        }
        let b = self.b;
        let Some(&c) = b.get(i) else {
            return Err(PErr::At("Expecting value", i));
        };
        let lit = |w: &str| b[i..].starts_with(w.as_bytes());
        match c {
            b'"' => {
                let (s, e) = self.string(i + 1)?;
                Ok((J::Str(s), e))
            }
            b'{' => self.object(i + 1, depth),
            b'[' => self.array(i + 1, depth),
            b'n' if lit("null") => Ok((J::Null, i + 4)),
            b't' if lit("true") => Ok((J::Bool(true), i + 4)),
            b'f' if lit("false") => Ok((J::Bool(false), i + 5)),
            _ => {
                if let Some(r) = self.number(i) {
                    return r;
                }
                for w in ["NaN", "Infinity", "-Infinity"] {
                    if lit(w) {
                        return Err(PErr::Plain(format!("{w} isn't a JSON number")));
                    }
                }
                Err(PErr::At("Expecting value", i))
            }
        }
    }

    fn number(&self, i: usize) -> Option<Result<(J, usize), PErr>> {
        let b = self.b;
        let digit = |k: usize| b.get(k).is_some_and(|c| c.is_ascii_digit());
        let mut k = i;
        if b.get(k) == Some(&b'-') {
            k += 1;
        }
        if b.get(k) == Some(&b'0') {
            k += 1;
        } else if digit(k) && b[k] != b'0' {
            while digit(k) {
                k += 1;
            }
        } else {
            return None;
        }
        let int_end = k;
        if b.get(k) == Some(&b'.') && digit(k + 1) {
            k += 1;
            while digit(k) {
                k += 1;
            }
        }
        if matches!(b.get(k), Some(b'e' | b'E')) {
            let mut e = k + 1;
            if matches!(b.get(e), Some(b'+' | b'-')) {
                e += 1;
            }
            if digit(e) {
                while digit(e) {
                    e += 1;
                }
                k = e;
            }
        }
        let t = &self.src[i..k];
        if k == int_end {
            return Some(Ok((
                t.parse::<i64>()
                    .map(J::Int)
                    .unwrap_or_else(|_| J::Float(t.parse::<f64>().unwrap_or(f64::INFINITY))),
                k,
            )));
        }
        let v: f64 = t.parse().unwrap_or(f64::INFINITY);
        if !v.is_finite() {
            return Some(Err(PErr::Plain(format!(
                "the number {} is too big",
                first_chars(t, 20)
            ))));
        }
        Some(Ok((J::Float(v), k)))
    }

    /// A string from just after its opening quote.
    fn string(&self, start: usize) -> Result<(String, usize), PErr> {
        let b = self.b;
        let mut out = String::new();
        let mut i = start;
        let mut run = i;
        loop {
            let Some(&c) = b.get(i) else {
                return Err(PErr::At("Unterminated string starting at", start - 1));
            };
            match c {
                b'"' => {
                    out.push_str(&self.src[run..i]);
                    return Ok((out, i + 1));
                }
                b'\\' => {
                    out.push_str(&self.src[run..i]);
                    let Some(&e) = b.get(i + 1) else {
                        return Err(PErr::At("Unterminated string starting at", start - 1));
                    };
                    let simple = match e {
                        b'"' => Some('"'),
                        b'\\' => Some('\\'),
                        b'/' => Some('/'),
                        b'b' => Some('\u{8}'),
                        b'f' => Some('\u{c}'),
                        b'n' => Some('\n'),
                        b'r' => Some('\r'),
                        b't' => Some('\t'),
                        _ => None,
                    };
                    if let Some(ch) = simple {
                        out.push(ch);
                        i += 2;
                    } else if e == b'u' {
                        let hex = |k: usize| -> Option<u32> {
                            let h = b.get(k..k + 4)?;
                            if !h.iter().all(|c| c.is_ascii_hexdigit()) {
                                return None;
                            }
                            u32::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()
                        };
                        let Some(u) = hex(i + 2) else {
                            return Err(PErr::At("Invalid \\uXXXX escape", i + 1));
                        };
                        i += 6;
                        let mut cp = u;
                        if (0xd800..0xdc00).contains(&u)
                            && b.get(i) == Some(&b'\\')
                            && b.get(i + 1) == Some(&b'u')
                        {
                            if let Some(lo) = hex(i + 2).filter(|lo| (0xdc00..0xe000).contains(lo))
                            {
                                cp = 0x10000 + ((u - 0xd800) << 10) + (lo - 0xdc00);
                                i += 6;
                            }
                        }
                        out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                    } else {
                        return Err(PErr::At("Invalid \\escape", i));
                    }
                    run = i;
                }
                c if c < 0x20 => return Err(PErr::At("Invalid control character at", i)),
                _ => i += 1,
            }
        }
    }

    fn object(&self, i: usize, depth: usize) -> Result<(J, usize), PErr> {
        let b = self.b;
        let mut pairs: Vec<(String, J)> = Vec::new();
        let mut i = self.ws(i);
        match b.get(i) {
            Some(b'}') => return Ok((J::Obj(pairs), i + 1)),
            Some(b'"') => {}
            _ => {
                return Err(PErr::At(
                    "Expecting property name enclosed in double quotes",
                    i,
                ))
            }
        }
        loop {
            let (k, e) = self.string(i + 1)?;
            i = self.ws(e);
            if b.get(i) != Some(&b':') {
                return Err(PErr::At("Expecting ':' delimiter", i));
            }
            i = self.ws(i + 1);
            let (v, e) = self.value(i, depth + 1)?;
            pairs.push((k, v));
            i = self.ws(e);
            match b.get(i) {
                Some(b'}') => {
                    i += 1;
                    break;
                }
                Some(b',') => {}
                _ => return Err(PErr::At("Expecting ',' delimiter", i)),
            }
            let comma = i;
            i = self.ws(i + 1);
            match b.get(i) {
                Some(b'"') => {}
                Some(b'}') => {
                    return Err(PErr::At(
                        "Illegal trailing comma before end of object",
                        comma,
                    ))
                }
                _ => {
                    return Err(PErr::At(
                        "Expecting property name enclosed in double quotes",
                        i,
                    ))
                }
            }
        }
        let mut seen = HashSet::new();
        for (k, _) in &pairs {
            if !seen.insert(k.as_str()) {
                return Err(PErr::Plain(format!("the key \"{k}\" is in it twice")));
            }
        }
        Ok((J::Obj(pairs), i))
    }

    fn array(&self, i: usize, depth: usize) -> Result<(J, usize), PErr> {
        let b = self.b;
        let mut items = Vec::new();
        let mut i = self.ws(i);
        if b.get(i) == Some(&b']') {
            return Ok((J::Arr(items), i + 1));
        }
        loop {
            let (v, e) = self.value(i, depth + 1)?;
            items.push(v);
            i = self.ws(e);
            match b.get(i) {
                Some(b']') => return Ok((J::Arr(items), i + 1)),
                Some(b',') => {}
                _ => return Err(PErr::At("Expecting ',' delimiter", i)),
            }
            let comma = i;
            i = self.ws(i + 1);
            if b.get(i) == Some(&b']') {
                return Err(PErr::At(
                    "Illegal trailing comma before end of array",
                    comma,
                ));
            }
        }
    }

    fn parse(&self) -> Result<J, String> {
        let run = || -> Result<J, PErr> {
            let i = self.ws(0);
            let (v, e) = self.value(i, 0)?;
            let e = self.ws(e);
            if e != self.b.len() {
                return Err(PErr::At("Extra data", e));
            }
            Ok(v)
        };
        run().map_err(|e| match e {
            PErr::Plain(s) => s,
            PErr::At(msg, at) => {
                let before = &self.src[..at.min(self.src.len())];
                let pos = before.chars().count();
                let line = before.matches('\n').count() + 1;
                let col = match before.rfind('\n') {
                    Some(nl) => pos - self.src[..nl].chars().count(),
                    None => pos + 1,
                };
                format!("{msg}: line {line} column {col} (char {pos})")
            }
        })
    }
}

fn utf8_sig(data: &[u8]) -> Option<&str> {
    let d = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
    std::str::from_utf8(d).ok()
}

/// JSON the strict way, or Refuse with why.
fn load_json(name: &str, data: &[u8], cap: usize, want_obj: bool) -> Result<J, Refuse> {
    if data.len() > cap {
        let how = if cap >= 1_048_576 {
            format!("{name} is over {} MB", (cap / 1_048_576).max(1))
        } else {
            format!("{name} is over {} bytes", commas(cap as i64))
        };
        return Err(format!("{how}: make it smaller (one is a few KB)"));
    }
    let Some(text) = utf8_sig(data) else {
        return Err(format!(
            "{name} isn't UTF-8 text: save it as UTF-8 in your text editor"
        ));
    };
    if depth_of(text) > MAX_DEPTH {
        return Err(format!(
            "{name} is nested more than {MAX_DEPTH} deep: look for a run of extra brackets (a spec sheet is a few levels deep)"
        ));
    }
    let v = Parser { b: text.as_bytes(), src: text }.parse().map_err(|e| {
        format!(
            "{name} isn't valid JSON ({}): fix it at that line and column (often a missing or extra comma, or a quote)",
            first_chars(&e, 120)
        )
    })?;
    let ok = if want_obj {
        v.is_obj()
    } else {
        v.arr().is_some()
    };
    if !ok {
        return Err(if want_obj {
            format!("{name} must be a JSON object: it starts with {{")
        } else {
            format!("{name} must be a JSON array: it starts with [")
        });
    }
    Ok(v)
}

// ------------------------------------------------------------------------------------------------------------ small parts

fn num(
    o: &J,
    key: &str,
    lo: f64,
    hi: f64,
    w: &str,
    bad: &mut Vec<String>,
    required: bool,
) -> Option<f64> {
    let Some(v) = (if o.is_obj() { o.get(key) } else { None }) else {
        if required {
            bad.push(format!("{w}: \"{key}\" is missing: add it, a number"));
        }
        return None;
    };
    let Some(x) = v.num() else {
        bad.push(format!(
            "{w}: \"{key}\" isn't a number: write a number, like 1200, not \"1200\""
        ));
        return None;
    };
    if x < lo || x > hi {
        bad.push(format!(
            "{w}: \"{key}\" is {}; it must be from {} to {}",
            nice(x),
            nice(lo),
            nice(hi)
        ));
        return None;
    }
    Some(x)
}

fn text_ok_str(s: &str, most: usize) -> Option<String> {
    let n = s.chars().count();
    if n > most {
        return Some(format!(
            "is {} characters ({most} at most): shorten it",
            commas(n as i64)
        ));
    }
    if s.chars().any(|c| (c as u32) < 32 || BIDI.contains(&c)) {
        return Some(
            "has control or direction characters in it: type it again in plain text".into(),
        );
    }
    None
}

fn text_ok(s: &J, most: usize) -> Option<String> {
    match s.s() {
        Some(t) => text_ok_str(t, most),
        None => Some("isn't text: write it in quotes".into()),
    }
}

fn name_res() -> &'static (regex::Regex, regex::Regex, regex::Regex) {
    static RE: std::sync::OnceLock<(regex::Regex, regex::Regex, regex::Regex)> =
        std::sync::OnceLock::new();
    RE.get_or_init(|| {
        let cur = r"[$\x{a2}-\x{a5}\x{20a0}-\x{20cf}]";
        (
            regex::Regex::new(r"[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]").unwrap(),
            regex::Regex::new(r"(?i)\bon sale ?\(").unwrap(),
            regex::Regex::new(&format!(
                r"(?i){cur}\s*\d|\d\s*{cur}|\d\s*(?:usd|eur|gbp|dollars?|euros?|bucks)\b|\b(?:usd|eur|gbp)\s*\d|\bnormally\s*\d"
            ))
            .unwrap(),
        )
    })
}

/// A pack's or a machine's name: the text rule, and nothing that reads like the dealer's own words (the name goes
/// into lists, the catalog and the wallet's purchase line). Full-width and look-alike forms count as the plain ones.
fn check_name_str(s: &str, most: usize) -> Option<String> {
    if let Some(why) = text_ok_str(s, most) {
        return Some(why);
    }
    let (odd, sale, money) = name_res();
    let nfkc = icu_normalizer::ComposingNormalizerBorrowed::new_nfkc();
    let plain = nfkc
        .normalize(s)
        .split(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if odd.is_match(s) {
        return Some(
            "has control, invisible or direction characters in it: type it again in plain text"
                .into(),
        );
    }
    if plain.contains('[') || plain.contains(']') {
        return Some("has square brackets in it: take them out, or use round ones".into());
    }
    if sale.is_match(&plain) {
        return Some(
            "has \"on sale (\" in it: take it out (the dealer writes sales itself)".into(),
        );
    }
    if money.is_match(&plain) {
        return Some("has a price in it: take it out (prices are set on zirtola.com)".into());
    }
    None
}

fn check_name(s: &J, most: usize) -> Option<String> {
    match s.s() {
        Some(t) => check_name_str(t, most),
        None => Some("isn't text: write it in quotes".into()),
    }
}

/// Python's `str.strip()`.
fn py_strip(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
}

/// `^[a-z0-9_-]{lo,hi}$` (Python's `$` also takes one newline at the end).
fn id_ok(s: &str, lo: usize, hi: usize) -> bool {
    let s = s.strip_suffix('\n').unwrap_or(s);
    (lo..=hi).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// The DEVICES regex: `^(con|prn|aux|nul|com[1-9]|lpt[1-9]|conin\$|conout\$)(\..*)?$`, any case.
fn is_device(s: &str) -> bool {
    let s = s.strip_suffix('\n').unwrap_or(s);
    let (base, rest) = match s.find('.') {
        Some(k) => (&s[..k], Some(&s[k..])),
        None => (s, None),
    };
    if rest.is_some_and(|r| r.contains('\n')) {
        return false;
    }
    let b = base.to_ascii_lowercase();
    let numbered = |p: &str| {
        b.len() == 4
            && b.starts_with(p)
            && b.as_bytes()[3].is_ascii_digit()
            && b.as_bytes()[3] != b'0'
    };
    matches!(
        b.as_str(),
        "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
    ) || numbered("com")
        || numbered("lpt")
}

fn act_name_ok(n: &J) -> bool {
    n.s().is_some_and(|s| {
        (1..=24).contains(&s.chars().count())
            && s.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
    })
}

fn kind_ok(name: &str, data: &[u8]) -> Option<String> {
    let ext = match name.rfind('.') {
        Some(k) => name[k + 1..].to_lowercase(),
        None => String::new(),
    };
    match ext.as_str() {
        "json" => {
            let Some(s) = utf8_sig(data) else {
                return Some("isn't UTF-8 text: save it as UTF-8 in your text editor".into());
            };
            if s.trim_start().starts_with(['{', '[']) {
                None
            } else {
                Some("isn't JSON (a .json file starts with { or [): fix it, or take it out".into())
            }
        }
        "glb" => {
            if data.len() < 12 || &data[..4] != b"glTF" {
                return Some("isn't a binary glTF: export it again as glTF Binary (.glb)".into());
            }
            if le32(data, 8) as usize == data.len() {
                None
            } else {
                Some("isn't as long as its header says (cut short?): export it again as glTF Binary (.glb)".into())
            }
        }
        "png" => {
            if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Some("isn't a PNG: save it as PNG from an image program (a renamed JPEG isn't one)".into());
            }
            let mut i = 8usize;
            while i + 8 <= data.len() {
                let n = be32(data, i) as usize;
                let t = &data[i + 4..i + 8];
                i = i.saturating_add(12).saturating_add(n);
                if t == b"IEND" {
                    return if i == data.len() {
                        None
                    } else {
                        Some("has bytes after its end: save it again from an image program".into())
                    };
                }
            }
            Some("has no end (cut short?): save it again from an image program".into())
        }
        "jpg" | "jpeg" => {
            if data.starts_with(b"\xff\xd8\xff") && data.ends_with(b"\xff\xd9") {
                None
            } else {
                Some("isn't a whole JPEG: save it again from an image program, or as PNG".into())
            }
        }
        "txt" | "md" => {
            if data.len() > MAX_TEXT {
                return Some(format!("is over {} MB (a readme is a few KB): shorten it", MAX_TEXT / 1_048_576));
            }
            let Some(s) = utf8_sig(data) else {
                return Some("isn't UTF-8 text: save it as UTF-8 in your text editor".into());
            };
            if s.chars().any(|c| (c as u32) < 32 && !matches!(c, '\t' | '\r' | '\n')) {
                return Some("has control characters in it (not text): save it as plain text".into());
            }
            None
        }
        _ => Some(
            "is a kind of file packs can't hold: take it out (a pack holds .json, .glb, .png, .jpg, .txt and .md files)"
                .into(),
        ),
    }
}

fn name_ok(n: &str) -> Option<String> {
    let parts: Vec<&str> = n.split(['/', '\\']).collect();
    let b = n.as_bytes();
    let drive = b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':';
    if n.starts_with(['/', '\\']) || drive || parts.contains(&"..") {
        return Some(
            "points outside the pack: zip the pack's own folder, so every path stays inside it"
                .into(),
        );
    }
    let len = n.chars().count();
    if len >= 200 {
        return Some(format!(
            "has a name {len} characters long (under 200): shorten its name or its folders'"
        ));
    }
    if n.chars().any(|c| BIDI.contains(&c)) {
        return Some("has direction marks in its name: rename it in plain letters".into());
    }
    if n.chars().any(|c| (c as u32) < 32 || c as u32 == 127) {
        return Some("has control characters in its name: rename it in plain letters".into());
    }
    if n.contains('\\') {
        return Some(
            "has a backslash in its name (zip names use /): zip it again with Windows' Compressed folder or 7-Zip".into(),
        );
    }
    for (i, part) in parts.iter().enumerate() {
        if *part == "." || (part.is_empty() && i < parts.len() - 1) {
            return Some(
                "has an empty or \".\" part in its path: zip the pack's folder again".into(),
            );
        }
        if !part.is_empty() && is_device(part) {
            return Some(
                "is named like a device (CON, PRN, AUX, NUL, COM1, LPT1 and the like): rename it"
                    .into(),
            );
        }
    }
    None
}

fn le32(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]])
}

fn be32(d: &[u8], i: usize) -> u32 {
    u32::from_be_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]])
}

fn be16(d: &[u8], i: usize) -> u32 {
    u16::from_be_bytes([d[i], d[i + 1]]) as u32
}

// ------------------------------------------------------------------------------------------------------------ levers

const LEVER_PADS: &[&str] = &["rb", "lb", "y", "l3", "dpad_up", "dpad_down"];
const LEVER_STICKS: &[&str] = &["left_x", "left_y", "right_x", "right_y"];
const LEVER_TAKEN: &[&str] = &[
    "W",
    "A",
    "S",
    "D",
    "Q",
    "E",
    "T",
    "G",
    "B",
    "X",
    "Z",
    "N",
    "C",
    "V",
    "M",
    "SpaceBar",
    "Escape",
    "Tab",
    "Enter",
    "BackSpace",
    "PageUp",
    "PageDown",
    "Tilde",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
];
const DIGIT_NAMES: &[&str] = &[
    "Zero", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine",
];
const LEVER_KEYS_NAMED: &[&str] = &[
    "Insert",
    "Delete",
    "Home",
    "End",
    "Up",
    "Down",
    "Left",
    "Right",
    "Comma",
    "Period",
    "Slash",
    "Semicolon",
    "Apostrophe",
    "LeftBracket",
    "RightBracket",
    "Backslash",
    "Hyphen",
    "Equals",
    "Underscore",
    "Add",
    "Subtract",
    "Multiply",
    "Divide",
    "Decimal",
];

fn lever_key(x: &str) -> bool {
    (x.len() == 1 && x.as_bytes()[0].is_ascii_uppercase())
        || DIGIT_NAMES.contains(&x)
        || LEVER_KEYS_NAMED.contains(&x)
        || x.strip_prefix("NumPad")
            .is_some_and(|d| DIGIT_NAMES.contains(&d))
}

fn check_levers(s: &J, wh: &str, ck: &mut Ck) {
    let Some(lv) = s.get("levers") else { return };
    if lv.is_null() {
        return;
    }
    let Some(lv) = lv.obj() else {
        ck.bad.push(format!(
            "{wh}: \"levers\" must be an object: {{ \"<lever>\": {{ \"keys\": [\"O\", \"U\"], \"pad\": \"rb\", \"mode\": \"hold\", \"label\": \"...\" }} }}"
        ));
        return;
    };
    if lv.len() > 16 {
        ck.bad.push(format!("{wh}: \"levers\": 16 at most"));
    }
    let mut owner: HashMap<String, String> = HashMap::new();
    for (name, o) in lv {
        let w = format!("{wh} levers.{name}");
        if !o.is_obj() || py_strip(name).is_empty() || name.chars().count() > 32 {
            ck.bad.push(format!(
                "{w}: a lever's name (32 letters at most) and an object"
            ));
            continue;
        }
        let mut used: Vec<String> = Vec::new();
        if let Some(k) = o.get("keys") {
            let ks: Option<Vec<&str>> = k
                .arr()
                .filter(|a| a.len() == 2)
                .and_then(|a| a.iter().map(|x| x.s()).collect());
            match ks {
                None => ck.bad.push(format!(
                    "{w}.keys: two keyboard keys, [plus, minus] (as [\"O\", \"U\"])"
                )),
                Some(ks) => {
                    if ks[0] == ks[1] || ks.iter().any(|x| LEVER_TAKEN.contains(x) || !lever_key(x))
                    {
                        ck.bad.push(format!(
                            "{w}.keys: \"{}\", \"{}\": two different keyboard keys by their names (as \"O\", \"Insert\", \"NumPadEight\"), not the driving's (W A S D Q E T G B X Z N C V M, Space, Page Up / Down), F keys, Esc or Tab",
                            ks[0], ks[1]
                        ));
                    } else {
                        used.extend(ks.iter().map(|x| x.to_string()));
                    }
                }
            }
        }
        if let Some(p) = o.get("pad") {
            let ps: Option<Vec<&J>> = match p {
                J::Str(_) => Some(vec![p]),
                J::Arr(a) => Some(a.iter().collect()),
                _ => None,
            };
            let mut ok = false;
            if let Some(ps) = ps.filter(|ps| !ps.is_empty() && ps.iter().all(|x| x.s().is_some())) {
                let low: Vec<String> = ps
                    .iter()
                    .map(|x| x.s().unwrap_or_default().to_lowercase())
                    .collect();
                ok = (low.len() == 1
                    && (low[0] == "none" || LEVER_STICKS.contains(&low[0].as_str())))
                    || (low.len() == 2
                        && low.iter().all(|x| LEVER_PADS.contains(&x.as_str()))
                        && low[0] != low[1]);
                if ok && low != ["none"] {
                    used.extend(low);
                }
            }
            if !ok {
                ck.bad.push(format!(
                    "{w}.pad: a stick (\"left_x\", \"left_y\", \"right_x\", \"right_y\"), two buttons [plus, minus] of \"rb\", \"lb\", \"y\", \"l3\", \"dpad_up\", \"dpad_down\", or \"none\" (the other buttons are the machine's own)"
                ));
            }
            if o.get("invert").is_some_and(|v| !matches!(v, J::Bool(_))) {
                ck.bad.push(format!("{w}.invert: true or false"));
            }
        }
        if let Some(m) = o.get("mode") {
            let m = py_str(m).to_lowercase();
            if m != "hold" && m != "press" {
                ck.bad.push(format!(
                    "{w}.mode: \"hold\" (moves while held, the default) or \"press\" (a press runs it all the way, the next stops it)"
                ));
            }
        }
        if let Some(l) = o.get("label") {
            if l.s().is_none_or(|t| py_strip(t).is_empty()) {
                ck.warn
                    .push(format!("{w}.label: empty; the lever's name shows"));
            }
        }
        for u in used {
            if let Some(o) = owner.get(&u) {
                ck.bad.push(format!("{w}: {u} is levers.{o}'s too"));
            } else {
                owner.insert(u, name.clone());
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------------------ actions

const ACT_TYPES: &[&str] = &["lights", "sequence", "fuel", "water", "service"];
const ACT_FIELDS: &[&str] = &[
    "type",
    "label",
    "group",
    "steps",
    "capacity_l",
    "pump_lpm",
    "reach_m",
    "fill_lps",
    "spray_lps",
    "spray_width_m",
    "spray",
];

fn check_actions(s: &J, wh: &str, there: &dyn Fn(&J) -> bool, ck: &mut Ck) {
    let mut levers: HashSet<String> = HashSet::new();
    for (_, c) in s.g("cylinders").obj().unwrap_or_default() {
        if let Some(l) = c.g("lever").s() {
            levers.insert(l.to_string());
        }
    }
    for (_, p) in s.g("pins").obj().unwrap_or_default() {
        if let Some(l) = p.g("motor").g("lever").s() {
            levers.insert(l.to_string());
        }
    }
    let mut groups: HashSet<String> = HashSet::new();
    for l in s.g("lamps").arr().unwrap_or_default() {
        if let Some(g) = l.get("group") {
            if act_name_ok(g) {
                groups.insert(g.s().unwrap_or_default().to_string());
            } else {
                ck.bad.push(format!(
                    "{wh}: a lamp's \"group\" is lower case letters, digits and _, up to 24"
                ));
            }
        }
    }
    if !s.has("actions") && !s.has("stations") && groups.is_empty() {
        return;
    }
    let mut names: HashSet<String> = HashSet::new();
    let mut lights: HashSet<String> = HashSet::new();
    let acts = s.g_or("actions", &EMPTY_OBJ);
    let acts = match acts.obj() {
        Some(a) => a,
        None => {
            ck.bad.push(format!(
                "{wh}: \"actions\" must be an object: {{ \"<name>\": {{ \"type\": \"lights\" | \"sequence\" | \"fuel\" | \"water\" | \"service\", ... }} }}"
            ));
            &[]
        }
    };
    if acts.len() > 12 {
        ck.bad
            .push(format!("{wh}: at most 12 actions (it has {})", acts.len()));
    }
    let mut sorted: Vec<&(String, J)> = acts.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut kinds: HashMap<&str, usize> = HashMap::new();
    for (n, a) in sorted.into_iter().take(12) {
        let w = format!("{wh} actions.{}", first_chars(n, 30));
        let bad = &mut ck.bad;
        if !act_name_ok(&J::Str(n.clone())) {
            bad.push(format!(
                "{w}: an action's name is lower case letters, digits and _, up to 24"
            ));
            continue;
        }
        if levers.contains(n) {
            bad.push(format!("{w}: a lever has that name already"));
            continue;
        }
        if !a.is_obj() {
            bad.push(format!("{w} must be an object"));
            continue;
        }
        let Some(t) = a
            .g("type")
            .s()
            .and_then(|t| ACT_TYPES.iter().find(|x| **x == t))
            .copied()
        else {
            bad.push(format!(
                "{w}: \"type\" is \"lights\", \"sequence\", \"fuel\", \"water\" or \"service\""
            ));
            continue;
        };
        names.insert(n.clone());
        *kinds.entry(t).or_insert(0) += 1;
        if a.get("label").is_some_and(|l| l.s().is_none()) {
            bad.push(format!("{w}: \"label\" must be text"));
        }
        for (k, _) in a.obj().unwrap_or_default() {
            if !ACT_FIELDS.contains(&k.as_str()) {
                ck.warn
                    .push(format!("{w}: \"{k}\" isn't a field an action has; ignored"));
            }
        }
        let bad = &mut ck.bad;
        match t {
            "lights" => {
                let g = a.g("group");
                if !act_name_ok(g) {
                    bad.push(format!(
                        "{w}: \"group\" names the lamps it switches (their \"group\" in \"lamps\")"
                    ));
                } else if !groups.contains(g.s().unwrap_or_default()) {
                    bad.push(format!("{w}: no lamp has the group \"{}\"", py_str(g)));
                } else {
                    lights.insert(g.s().unwrap_or_default().to_string());
                }
            }
            "sequence" => {
                let st = a.g("steps").arr().filter(|st| (1..=8).contains(&st.len()));
                let Some(st) = st else {
                    bad.push(format!("{w}: \"steps\" is a list of 1 to 8 {{ \"lever\": ..., \"to\": \"+\" or \"-\" }}"));
                    continue;
                };
                for (i, x) in st.iter().enumerate() {
                    if !x.is_obj() {
                        bad.push(format!("{w}: steps[{i}] must be an object"));
                        continue;
                    }
                    if !x.g("lever").s().is_some_and(|l| levers.contains(l)) {
                        bad.push(format!(
                            "{w}: steps[{i}]: \"lever\" must be one of the machine's levers (its cylinders' or motors' \"lever\")"
                        ));
                    }
                    if !(x.g("to").eq_str("+") || x.g("to").eq_str("-")) {
                        bad.push(format!("{w}: steps[{i}]: \"to\" is \"+\" or \"-\""));
                    }
                    num(
                        x,
                        "seconds",
                        1.0,
                        60.0,
                        &format!("{w} steps[{i}]"),
                        bad,
                        false,
                    );
                }
            }
            "fuel" => {
                if kinds[t] > 1 {
                    bad.push(format!("{w}: one fuel action a machine"));
                }
                num(a, "capacity_l", 50.0, 40000.0, &w, bad, false);
                num(a, "pump_lpm", 5.0, 400.0, &w, bad, false);
                num(a, "reach_m", 1.0, 20.0, &w, bad, false);
            }
            "water" => {
                if kinds[t] > 1 {
                    bad.push(format!("{w}: one water action a machine"));
                }
                if !a.has("capacity_l") {
                    bad.push(format!("{w}: \"capacity_l\" (100 to 40000) is needed"));
                }
                num(a, "capacity_l", 100.0, 40000.0, &w, bad, false);
                num(a, "fill_lps", 1.0, 100.0, &w, bad, false);
                num(a, "spray_lps", 0.5, 50.0, &w, bad, false);
                num(a, "spray_width_m", 0.5, 6.0, &w, bad, false);
                num(a, "reach_m", 1.0, 20.0, &w, bad, false);
                let sp = a.g("spray");
                if !(sp.s().is_some_and(|x| x.starts_with("SPRAY_")) && there(sp)) {
                    bad.push(format!(
                        "{w}: \"spray\" must name the spray bar's SPRAY_ node in the .glb"
                    ));
                }
            }
            _ => {
                num(a, "reach_m", 2.0, 25.0, &w, bad, false);
            }
        }
    }
    let empty = J::Arr(vec![]);
    let sts = match s.g_or("stations", &empty).arr() {
        Some(a) => a,
        None => {
            ck.bad.push(format!(
                "{wh}: \"stations\" must be a list: [{{ \"node\": \"STN_...\", \"radius_m\", \"label\", \"rows\" }}]"
            ));
            &[]
        }
    };
    if sts.len() > 6 {
        ck.bad.push(format!("{wh}: at most 6 stations"));
    }
    for (i, st) in sts.iter().take(6).enumerate() {
        let w = format!("{wh} stations[{i}]");
        if !st.is_obj() {
            ck.bad.push(format!("{w} must be an object"));
            continue;
        }
        let nd = st.g("node");
        if !(nd.s().is_some_and(|x| x.starts_with("STN_")) && there(nd)) {
            ck.bad
                .push(format!("{w}: \"node\" must name an STN_ node in the .glb"));
        }
        num(st, "radius_m", 0.5, 4.0, &w, &mut ck.bad, false);
        if let Some(rows) = st.get("rows") {
            match rows.arr().filter(|r| (1..=16).contains(&r.len())) {
                None => ck.bad.push(format!(
                    "{w}: \"rows\" is a list of 1 to 16 lever or action names"
                )),
                Some(rows) => {
                    for r in rows {
                        let known = r
                            .s()
                            .is_some_and(|x| levers.contains(x) || names.contains(x));
                        if !known {
                            ck.bad.push(format!(
                                "{w}: \"rows\": \"{}\" isn't one of its levers or actions",
                                first_chars(&py_str(r), 30)
                            ));
                        }
                    }
                }
            }
        }
    }
    let mut left: Vec<&String> = groups.iter().filter(|g| !lights.contains(*g)).collect();
    left.sort();
    for g in left {
        ck.warn.push(format!(
            "{wh}: lamp group \"{g}\" has no \"lights\" action: those lamps never come on"
        ));
    }
}

// ------------------------------------------------------------------------------------------------------------ the .glb

/// (json, bin length) of a .glb, checked: chunks inside the file, the JSON strict.
fn glb_parse(data: &[u8], wh: &str) -> Result<(J, usize), Refuse> {
    if data.len() > MAX_GLB {
        return Err(format!(
            "{wh} is over {} MB: use fewer triangles or smaller textures",
            MAX_GLB / 1_048_576
        ));
    }
    if data.len() < 20 || &data[..4] != b"glTF" {
        return Err(format!(
            "{wh} isn't a binary glTF: export it again as glTF Binary (.glb)"
        ));
    }
    let (ver, length) = (le32(data, 4), le32(data, 8) as usize);
    if ver != 2 || length != data.len() {
        return Err(format!(
            "{wh} isn't a whole glTF 2 file (not as long as its header says): export it again as glTF Binary (.glb)"
        ));
    }
    let (jl, jt) = (le32(data, 12) as usize, le32(data, 16));
    if jt != 0x4E4F_534A || 20 + jl > data.len() {
        return Err(format!(
            "{wh}: its JSON chunk isn't there whole: export it again as glTF Binary (.glb)"
        ));
    }
    let g = load_json(
        &format!("{wh} (its JSON)"),
        &data[20..20 + jl],
        16 * 1024 * 1024,
        true,
    )?;
    let mut binlen = 0;
    let rest = 20 + jl;
    if rest + 8 <= data.len() {
        let (bl, bt) = (le32(data, rest) as usize, le32(data, rest + 4));
        if bt != 0x004E_4942 || rest + 8 + bl > data.len() {
            return Err(format!(
                "{wh}: its binary chunk isn't there whole: export it again as glTF Binary (.glb)"
            ));
        }
        binlen = bl;
    }
    Ok((g, binlen))
}

/// The .glb's own sense: counts, indices, one parent each, no loops, buffers inside it, places finite and near.
/// Returns each node's parent (-1 for none).
fn glb_check(g: &J, binlen: usize, wh: &str, bad: &mut Vec<String>) -> Result<Vec<i64>, Refuse> {
    let empty = J::Arr(vec![]);
    let lists: Vec<Option<&[J]>> = ["nodes", "meshes", "accessors", "bufferViews", "buffers"]
        .iter()
        .map(|k| g.g_or(k, &empty).arr())
        .collect();
    let (Some(nodes), Some(meshes), Some(acc), Some(views), Some(bufs)) =
        (lists[0], lists[1], lists[2], lists[3], lists[4])
    else {
        return Err(format!(
            "{wh}: nodes, meshes, accessors, bufferViews and buffers must be lists: export it again as glTF Binary (.glb)"
        ));
    };
    if nodes.len() > MAX_NODES {
        return Err(format!(
            "{wh}: {} nodes ({} at most): join objects that move together, and delete empties you don't use",
            commas(nodes.len() as i64),
            commas(MAX_NODES as i64)
        ));
    }
    if meshes.len() > MAX_MESHES {
        return Err(format!(
            "{wh}: {} meshes ({} at most): join objects that move together (Ctrl+J in Blender)",
            commas(meshes.len() as i64),
            commas(MAX_MESHES as i64)
        ));
    }
    if !nodes.iter().all(|n| n.is_obj()) {
        return Err(format!(
            "{wh}: every node must be an object: export it again as glTF Binary (.glb)"
        ));
    }
    let images = g.g_or("images", &empty).arr().unwrap_or_default();
    if bufs.iter().any(|b| b.has("uri")) || images.iter().any(|im| im.has("uri")) {
        bad.push(format!(
            "{wh}: the .glb points to files outside it: export as glTF Binary (.glb), not glTF Separate, so its textures are inside it"
        ));
    }
    let n = nodes.len();
    let mut parent = vec![-1i64; n];
    for (i, nd) in nodes.iter().enumerate() {
        let ch = nd.g_or("children", &empty);
        let Some(ch) = ch.arr() else {
            return Err(format!(
                "{wh}: node {i}'s children must be a list: export it again as glTF Binary (.glb)"
            ));
        };
        for c in ch {
            let ci = match c {
                J::Int(k) if *k >= 0 && (*k as usize) < n => *k as usize,
                _ => {
                    return Err(format!(
                        "{wh}: node {i} has a child {} that isn't a node: export it again as glTF Binary (.glb)",
                        py_repr(c)
                    ))
                }
            };
            if ci == i || parent[ci] != -1 {
                return Err(format!(
                    "{wh}: node {ci} has two parents, or is its own: export it again as glTF Binary (.glb)"
                ));
            }
            parent[ci] = i as i64;
        }
        if let Some(m) = nd.get("mesh") {
            if !m
                .pyint()
                .is_some_and(|k| k >= 0 && (k as usize) < meshes.len())
            {
                return Err(format!(
                    "{wh}: node {i}'s mesh {} isn't a mesh: export it again as glTF Binary (.glb)",
                    py_repr(m)
                ));
            }
        }
        for (key, size) in [("translation", 3), ("rotation", 4), ("scale", 3)] {
            let v = nd.g(key);
            if v.is_null() {
                continue;
            }
            let ok = v.arr().is_some_and(|a| {
                a.len() == size
                    && a.iter()
                        .all(|x| x.num().is_some_and(|x| x.abs() <= MAX_COORD_M))
            });
            if !ok {
                return Err(format!(
                    "{wh}: node {i}'s {key} must be {size} finite numbers within 10 km: move it near the middle and apply its transforms (Ctrl+A in Blender)"
                ));
            }
        }
    }
    // (a loop with no way in: every node in it has a parent; walking up from each, at most len(nodes) steps)
    let mut state = vec![0u8; n];
    for i in 0..n {
        let mut path = Vec::new();
        let mut j = i as i64;
        while j != -1 && state[j as usize] == 0 {
            state[j as usize] = 1;
            path.push(j as usize);
            j = parent[j as usize];
        }
        if j != -1 && state[j as usize] == 1 {
            return Err(format!("{wh}: the nodes' parents go round in a loop: export it again as glTF Binary (.glb)"));
        }
        for p in path {
            state[p] = 2;
        }
    }
    let mut view_len = Vec::with_capacity(views.len());
    for (i, v) in views.iter().enumerate() {
        let bl = v
            .obj()
            .and_then(|_| v.g_or("byteLength", &J::Int(-1)).num())
            .filter(|x| *x >= 0.0);
        let Some(bl) = bl else {
            return Err(format!(
                "{wh}: bufferView {i} has no length: export it again as glTF Binary (.glb)"
            ));
        };
        let buffer_ok = v.get("buffer").is_none_or(|b| b.eqnum() == Some(0.0));
        let off = v.get("byteOffset").map_or(Some(0.0), |o| o.eqnum());
        if !buffer_ok || off.is_none_or(|o| o + bl > binlen as f64) {
            return Err(format!("{wh}: bufferView {i} reaches past the file's data: export it again as glTF Binary (.glb)"));
        }
        view_len.push(bl);
    }
    for (i, a) in acc.iter().enumerate() {
        let count = a
            .obj()
            .and_then(|_| a.g("count").pyint())
            .filter(|c| *c >= 0);
        let Some(count) = count else {
            return Err(format!(
                "{wh}: accessor {i} has no count: export it again as glTF Binary (.glb)"
            ));
        };
        let bv = a.g("bufferView");
        if !bv.is_null() {
            let Some(bv) = bv
                .pyint()
                .filter(|k| *k >= 0 && (*k as usize) < views.len())
            else {
                return Err(format!("{wh}: accessor {i}'s bufferView isn't one: export it again as glTF Binary (.glb)"));
            };
            let comp = match a.g("componentType").eqnum().map(|c| c as i64) {
                Some(5120 | 5121) => 1.0,
                Some(5122 | 5123) => 2.0,
                _ => 4.0,
            };
            let size = match a.g("type").s() {
                Some("VEC2") => 2.0,
                Some("VEC3") => 3.0,
                Some("VEC4") => 4.0,
                Some("MAT4") => 16.0,
                _ => 1.0,
            };
            let off = a
                .get("byteOffset")
                .map_or(0.0, |o| o.eqnum().unwrap_or(0.0));
            let need = off + count as f64 * comp * size;
            if count != 0 && need > view_len[bv as usize] + 3.0 {
                return Err(format!("{wh}: accessor {i} reaches past its bufferView: export it again as glTF Binary (.glb)"));
            }
        }
    }
    for (mi, m) in meshes.iter().enumerate() {
        let prims = if m.is_obj() {
            m.g_or("primitives", &empty).arr()
        } else {
            None
        };
        let Some(prims) = prims else {
            return Err(format!(
                "{wh}: mesh {mi} has no primitives list: export it again as glTF Binary (.glb)"
            ));
        };
        for p in prims {
            if !p.is_obj() {
                continue;
            }
            let mut idx = vec![p.g("indices")];
            if let Some(at) = p.g("attributes").obj() {
                idx.extend(at.iter().map(|(_, v)| v));
            }
            for x in idx {
                if !x.is_null()
                    && !x
                        .pyint()
                        .is_some_and(|k| k >= 0 && (k as usize) < acc.len())
                {
                    return Err(format!(
                        "{wh}: mesh {mi} names an accessor that isn't there: export it again as glTF Binary (.glb)"
                    ));
                }
            }
        }
    }
    Ok(parent)
}

type M4 = [[f64; 4]; 4];

fn trs(n: &J) -> M4 {
    let v = |k: &str, d: &[f64]| -> Vec<f64> {
        match n.g(k).arr() {
            Some(a) => a.iter().map(|x| x.num().unwrap_or(0.0)).collect(),
            None => d.to_vec(),
        }
    };
    let t = v("translation", &[0.0, 0.0, 0.0]);
    let q = v("rotation", &[0.0, 0.0, 0.0, 1.0]);
    let s = v("scale", &[1.0, 1.0, 1.0]);
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let r = [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ];
    let mut m = [[0.0; 4]; 4];
    for i in 0..3 {
        m[i] = [r[i][0] * s[0], r[i][1] * s[1], r[i][2] * s[2], t[i]];
    }
    m[3] = [0.0, 0.0, 0.0, 1.0];
    m
}

fn mul(a: &M4, b: &M4) -> M4 {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, c) in row.iter_mut().enumerate() {
            *c = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

/// A node name as a key of Python's `places` dict (None for an unnamed node).
fn pkey(j: &J) -> String {
    match j {
        J::Str(s) => format!("s:{s}"),
        J::Null => "n".into(),
        other => format!("o:{}", py_repr(other)),
    }
}

/// Every node's place in the machine frame (x forward, y right, z up) and its parent's name, by node name (the last
/// node of a name wins, as in Python's dict), in the order the names first appear.
struct Places {
    order: Vec<String>,
    by: HashMap<String, ([f64; 3], J, J)>,
}

impl Places {
    fn new(nodes: &[J], parent: &[i64]) -> Places {
        let mut world: Vec<Option<M4>> = vec![None; nodes.len()];
        for i in 0..nodes.len() {
            let mut chain = Vec::new();
            let mut j = i as i64;
            while j != -1 && world[j as usize].is_none() {
                chain.push(j as usize);
                j = parent[j as usize];
            }
            for &k in chain.iter().rev() {
                let m = trs(&nodes[k]);
                world[k] = Some(if parent[k] == -1 {
                    m
                } else {
                    mul(world[parent[k] as usize].as_ref().unwrap_or(&m), &m)
                });
            }
        }
        let mut order = Vec::new();
        let mut by = HashMap::new();
        for (i, n) in nodes.iter().enumerate() {
            let m = world[i].unwrap_or([[0.0; 4]; 4]);
            let (x, y, z) = (m[0][3], m[1][3], m[2][3]);
            let name = n.g("name").clone();
            let pname = if parent[i] != -1 {
                nodes[parent[i] as usize].g("name").clone()
            } else {
                J::Null
            };
            let key = pkey(&name);
            if !by.contains_key(&key) {
                order.push(key.clone());
            }
            by.insert(key, ([z, -x, y], pname, name));
        }
        Places { order, by }
    }
    fn has(&self, n: &J) -> bool {
        matches!(
            n,
            J::Null | J::Str(_) | J::Int(_) | J::Float(_) | J::Bool(_)
        ) && self.by.contains_key(&pkey(n))
    }
    fn at(&self, n: &J) -> Option<[f64; 3]> {
        self.by.get(&pkey(n)).map(|p| p.0)
    }
    /// Python's `on(n)`: the parent's name, None when n isn't a place or has no parent.
    fn on(&self, n: &J) -> J {
        if self.has(n) {
            self.by[&pkey(n)].1.clone()
        } else {
            J::Null
        }
    }
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

// ------------------------------------------------------------------------------------------------------------ the pack

type Files = HashMap<String, Vec<u8>>;

fn read_zip(bytes: &[u8], ck: &mut Ck) -> Result<Files, Refuse> {
    if bytes.is_empty() {
        return Err("the file is empty (0 bytes): zip the pack's folder again".into());
    }
    if bytes.len() > MAX_ZIP {
        return Err(format!(
            "the pack is over {} MB: use fewer triangles or smaller textures",
            MAX_ZIP / 1_048_576
        ));
    }
    let unreadable = || {
        "it isn't a readable .zip (cut short, or not a zip at all): zip the pack's folder again (.zip, not .rar or .7z)"
            .to_string()
    };
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| unreadable())?;
    struct Info {
        index: usize,
        name: String,
        size: u64,
        encrypted: bool,
        link: bool,
    }
    let mut infos = Vec::new();
    for index in 0..z.len() {
        let f = z.by_index_raw(index).map_err(|_| unreadable())?;
        let name = f.name().to_string();
        if name.ends_with('/') {
            continue;
        }
        let link = f.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000);
        infos.push(Info {
            index,
            name,
            size: f.size(),
            encrypted: f.encrypted(),
            link,
        });
    }
    if infos.len() > MAX_FILES {
        return Err(format!(
            "{} files in it ({MAX_FILES} at most): take out the files the pack doesn't use",
            infos.len()
        ));
    }
    let mut seen: HashMap<String, String> = HashMap::new();
    let mut total = 0u64;
    for i in &infos {
        if let Some(why) = name_ok(&i.name) {
            return Err(format!("{}: {why}", py_repr_str(&i.name)));
        }
        let low = i.name.to_lowercase();
        if let Some(first) = seen.get(&low) {
            let as_ = if *first == i.name {
                String::new()
            } else {
                format!(" (as {first}: names that differ only in case count as one)")
            };
            return Err(format!("{} is in it twice{as_}: keep one", i.name));
        }
        seen.insert(low, i.name.clone());
        if i.encrypted {
            return Err(format!(
                "{} is encrypted (a pack is never locked): zip it again with no password",
                i.name
            ));
        }
        if i.link {
            return Err(format!(
                "{} is a link (a pack holds files only): copy the real file in its place",
                i.name
            ));
        }
        if i.size > MAX_FILE {
            return Err(format!(
                "{} is over {} MB unpacked: use fewer triangles or smaller textures",
                i.name,
                MAX_FILE / 1_048_576
            ));
        }
        total += i.size;
        if total > MAX_UNPACKED {
            return Err(format!(
                "over {} MB unpacked: use fewer triangles or smaller textures, or take out files the pack doesn't use",
                MAX_UNPACKED / 1_048_576
            ));
        }
    }
    let mut files = Files::new();
    for i in &infos {
        let fail = |e: String| {
            format!(
                "{} doesn't unpack ({}): zip the pack's folder again with Windows' Compressed folder or 7-Zip",
                i.name,
                first_chars(&e, 80)
            )
        };
        let mut data = Vec::with_capacity(i.size as usize);
        {
            let f = z.by_index(i.index).map_err(|e| fail(e.to_string()))?;
            f.take(i.size + 1)
                .read_to_end(&mut data)
                .map_err(|e| fail(e.to_string()))?;
        }
        if data.len() as u64 != i.size {
            return Err(fail(format!(
                "{} bytes, not the {} its header says",
                data.len(),
                i.size
            )));
        }
        if let Some(why) = kind_ok(&i.name, &data) {
            ck.bad.push(format!("{} {why}", i.name));
        }
        files.insert(i.name.clone(), data);
    }
    Ok(files)
}

fn check_manifest(man: &J, bad: &mut Vec<String>) {
    let pid = man.g("id");
    if !pid.s().is_some_and(|p| id_ok(p, 4, 40) && !is_device(p)) {
        bad.push(
            "manifest \"id\" must be 4 to 40 characters of a-z, 0-9, _ and -, like \"my_digger\""
                .into(),
        );
    }
    let one = J::Int(1);
    let fmt = man.g_or("format", &one);
    if matches!(fmt, J::Bool(_)) || !matches!(fmt.eqnum(), Some(1.0 | 2.0)) {
        bad.push(
            "manifest \"format\": write 2 for a pack (the game reads 1 or 2; 1 if it's left out)"
                .into(),
        );
    }
    let name = man.g("name");
    let why = match name.s() {
        Some(t) => check_name_str(py_strip(t), 60),
        None => check_name(name, 60),
    };
    if why.is_some() || name.s().is_some_and(|t| py_strip(t).is_empty()) {
        bad.push(format!(
            "manifest \"name\" {} (the game takes 1 to 60 characters)",
            why.unwrap_or_else(|| "is empty".into())
        ));
    }
    let v = man.g("version").num();
    if !v.is_some_and(|v| v == v.trunc() && (1.0..=1e9).contains(&v)) {
        bad.push(
            "manifest \"version\" must be a whole number, 1 or more: write 2, not \"2\" or 1.5"
                .into(),
        );
    }
    let allowed = ["machine", "attachment", "data", "paint", "blocks"];
    match man
        .g("types")
        .arr()
        .filter(|t| !t.is_empty() && t.iter().all(|x| x.s().is_some()))
    {
        None => {
            bad.push("manifest \"types\" must be a list, [\"machine\"] or [\"attachment\"]".into())
        }
        Some(types) => {
            let mut unknown: Vec<&str> = types
                .iter()
                .filter_map(|t| t.s())
                .filter(|t| !allowed.contains(t))
                .collect();
            unknown.sort();
            unknown.dedup();
            if !unknown.is_empty() {
                bad.push(format!(
                    "manifest \"types\": unknown {} (a pack is \"machine\" and / or \"attachment\"): take it out",
                    unknown.join(", ")
                ));
            }
        }
    }
    let empty = J::Arr(vec![]);
    match man.g_or("needs", &empty).arr() {
        None => bad.push("manifest \"needs\" must be a list, like [\"other_pack\"]".into()),
        Some(needs) => {
            if needs
                .iter()
                .any(|n| py_eq(if n.is_obj() { n.g("id") } else { n }, pid))
            {
                bad.push(
                    "manifest: a pack can't need itself: take its own id out of \"needs\"".into(),
                );
            }
        }
    }
    if let Some(a) = man.get("author") {
        if let Some(why) = text_ok(a, 40) {
            bad.push(format!("manifest \"author\" {why}"));
        }
    }
    if let Some(d) = man.get("description") {
        if !d.s().is_some_and(|d| d.chars().count() <= 2000) {
            bad.push("manifest \"description\" is over 2000 characters: shorten it".into());
        }
    }
}

/// A body's parents, up to the main body (stops at a loop).
fn body_ancestors(bodies: &J, b: &J) -> Vec<J> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut b = b.clone();
    while let Some(name) = b.s().map(str::to_string) {
        let Some(bd) = bodies.get(&name) else { break };
        if !seen.insert(name) {
            break;
        }
        let p = if bd.is_obj() {
            bd.g("parent").clone()
        } else {
            J::Null
        };
        if !p.truthy() {
            break;
        }
        out.push(p.clone());
        b = p;
    }
    out
}

fn in_keys(o: &J, k: &J) -> bool {
    k.s().is_some_and(|k| o.has(k))
}

/// A trailer's "hitch", a tractor's "fifth_wheel", a "tow" point and a dump body's "bed".
fn check_hitch_and_bed(
    s: &J,
    kind: &J,
    wh: &str,
    there: &dyn Fn(&J) -> bool,
    bodies: &J,
    drawn: &HashSet<String>,
    ck: &mut Ck,
) {
    let is_drawn = |j: &J| j.s().is_some_and(|x| drawn.contains(x));
    let named = |j: &J, pre: &str| j.s().is_some_and(|x| x.starts_with(pre)) && there(j);
    let h = s.g("hitch");
    if kind.eq_str("trailer") && !h.is_obj() {
        ck.bad.push(format!(
            "{wh}: a trailer needs a \"hitch\": {{\"node\": \"HITCH_...\", \"type\": \"ball\", \"eye\" or \"kingpin\"}}"
        ));
    } else if !h.is_null() && !kind.eq_str("trailer") {
        ck.warn.push(format!(
            "{wh}: \"hitch\" is for a trailer (kind \"trailer\"); it's ignored here"
        ));
    } else if h.is_obj() {
        let hw = format!("{wh} hitch");
        if !named(h.g("node"), "HITCH_") {
            ck.bad.push(format!(
                "{hw}: \"node\" must name the coupler's HITCH_ node in the .glb (where the ball sits in the coupler; a kingpin: where it meets the plate under the trailer)"
            ));
        }
        let ball = J::Str("ball".into());
        let t = h.g_or("type", &ball);
        if !(t.eq_str("ball") || t.eq_str("eye") || t.eq_str("kingpin")) {
            ck.bad.push(format!(
                "{hw}: \"type\" is \"ball\" (a ball coupler), \"eye\" (a drawbar eye) or \"kingpin\" (a semi trailer, on a tractor's fifth wheel)"
            ));
        } else if t.eq_str("kingpin") {
            ck.note.push(format!(
                "{wh}: a kingpin trailer couples on a fifth wheel only (a pack tractor's \"fifth_wheel\", or the game's semi tractor); it needs 0.5.7 or later (gp.packs.semi)"
            ));
        }
        let j = h.g("jack");
        if !j.is_null() && !named(j, "JACK_") {
            ck.bad.push(format!(
                "{hw}: \"jack\" must name a JACK_ node in the .glb (the top of the jack's leg)"
            ));
        }
        for (k, hi) in [
            ("jack_m", 1.5),
            ("jack_travel_m", 0.6),
            ("jack_stow_m", 0.6),
        ] {
            if h.has(k) {
                num(h, k, 0.0, hi, &hw, &mut ck.bad, true);
            }
        }
        if h.has("jack_leg") {
            let lg = h.g("jack_leg");
            let ok = is_drawn(lg)
                && lg
                    .s()
                    .and_then(|x| bodies.get(x))
                    .is_some_and(|b| b.is_obj() && b.g("parent").truthy());
            if !ok {
                ck.bad.push(format!(
                    "{hw}: \"jack_leg\" must name a body marked \"drawn\": true with a \"parent\" (the jack's inner leg and foot, its node at the JACK_ node)"
                ));
            } else if j.is_null() {
                ck.warn.push(format!(
                    "{hw}: \"jack_leg\" without a \"jack\": the leg doesn't move"
                ));
            }
        }
    }
    if let Some(fw) = s.get("fifth_wheel") {
        if !fw.is_obj() {
            ck.bad.push(format!(
                "{wh}: \"fifth_wheel\" must be an object: {{\"node\": \"FIFTH_...\", \"pitch_deg\", \"roll_deg\"}}"
            ));
        } else if kind.eq_str("attachment") {
            ck.warn.push(format!(
                "{wh}: \"fifth_wheel\" is for a machine or a trailer; it's ignored here"
            ));
        } else {
            let fww = format!("{wh} fifth_wheel");
            if !named(fw.g("node"), "FIFTH_") {
                ck.bad.push(format!(
                    "{fww}: \"node\" must name the plate's FIFTH_ node in the .glb (the middle of its jaws, on the plate's top face)"
                ));
            }
            if fw.has("pitch_deg") {
                num(fw, "pitch_deg", 3.0, 25.0, &fww, &mut ck.bad, true);
            }
            if fw.has("roll_deg") {
                num(fw, "roll_deg", 0.0, 8.0, &fww, &mut ck.bad, true);
            }
            ck.note.push(format!("{wh}: a fifth wheel takes semi trailers (a \"kingpin\" hitch) from 0.5.7 (gp.packs.semi)"));
        }
    }
    if let Some(tw) = s.get("tow") {
        if !tw.is_obj() {
            ck.bad.push(format!(
                "{wh}: \"tow\" must be an object: {{\"node\": \"TOW_...\", \"type\": \"ball\", \"pintle\" or \"eye\"}}"
            ));
        } else if kind.eq_str("attachment") {
            ck.warn.push(format!(
                "{wh}: \"tow\" is for a machine or a trailer; it's ignored here"
            ));
        } else {
            if !named(tw.g("node"), "TOW_") {
                ck.bad.push(format!(
                    "{wh} tow: \"node\" must name the tow point's TOW_ node in the .glb (the middle of the ball, or the hook's throat)"
                ));
            }
            let ball = J::Str("ball".into());
            let t = tw.g_or("type", &ball);
            if !(t.eq_str("ball") || t.eq_str("pintle") || t.eq_str("eye")) {
                ck.bad.push(format!(
                    "{wh} tow: \"type\" is \"ball\" (takes a ball coupler), \"pintle\" (a pintle hook) or \"eye\" (a drawbar pin; both take a drawbar eye); a fifth wheel is its own \"fifth_wheel\": {{\"node\": \"FIFTH_...\"}}"
                ));
            }
        }
    }
    let bd = s.g("bed");
    if bd.is_null() {
        return;
    }
    if !bd.is_obj() {
        ck.bad.push(format!("{wh}: \"bed\" must be an object"));
        return;
    }
    let bw = format!("{wh} bed");
    if !named(bd.g("node"), "BED_") {
        ck.bad.push(format!("{bw}: \"node\" must name a BED_ node in the .glb (the middle of the floor's tail edge)"));
    }
    let body = bd.g("body");
    if !body.is_null() && (!in_keys(bodies, body) || is_drawn(body)) {
        ck.bad.push(format!(
            "{bw}: \"body\" must name one of the physics bodies (not a \"drawn\" one)"
        ));
    }
    for (k, lo, hi, txt) in [
        ("length", 0.5, 14.0, "0.5 to 14.0"),
        ("width", 0.5, 3.2, "0.5 to 3.2"),
        ("height", 0.1, 3.0, "0.1 to 3.0"),
    ] {
        if !bd.has(k) {
            ck.bad.push(format!("{bw}: \"{k}\" is missing (m, {txt})"));
        } else {
            num(bd, k, lo, hi, &bw, &mut ck.bad, true);
        }
    }
    if bd.has("tail_lip") {
        num(bd, "tail_lip", 0.0, 0.5, &bw, &mut ck.bad, true);
    }
    let tip = bd.g("tip");
    if !tip.is_null() {
        let tw = format!("{wh} bed tip");
        if !tip.is_obj() {
            ck.bad.push(format!("{bw}: \"tip\" must be an object"));
            return;
        }
        let pins = if s.g("pins").is_obj() {
            s.g("pins")
        } else {
            &EMPTY_OBJ
        };
        let pn = tip.g("pin");
        if !in_keys(pins, pn) {
            ck.bad.push(format!(
                "{tw}: \"pin\" must name one of the \"pins\" (the one the tipping body turns on)"
            ));
        } else {
            let pin = pins.g(pn.s().unwrap_or_default());
            if pin.is_obj() && !body.is_null() && !py_eq(pin.g("child"), body) {
                ck.bad.push(format!(
                    "{tw}: pin {} turns \"{}\", not the bed's body \"{}\"",
                    py_str(pn),
                    py_str(pin.g("child")),
                    py_str(body)
                ));
            }
        }
        let tipj = J::Str("tip".into());
        let lv = tip.g_or("lever", &tipj);
        let ok = lv.s().is_some_and(|l| {
            let n = l.chars().count();
            n > 0 && n <= 24 && !l.contains(' ') && l == l.to_lowercase()
        });
        if !ok {
            ck.bad.push(format!(
                "{tw}: \"lever\" is the name its cylinder answers: lower case, no spaces"
            ));
        }
        if tip.has("max_deg") {
            num(tip, "max_deg", 5.0, 60.0, &tw, &mut ck.bad, true);
        }
        if tip.has("tail_open_deg") {
            num(tip, "tail_open_deg", 1.0, 60.0, &tw, &mut ck.bad, true);
        }
        if tip.has("control")
            && !(tip.g("control").eq_str("hold") || tip.g("control").eq_str("press"))
        {
            ck.bad.push(format!(
                "{tw}: \"control\" is \"hold\" (the body moves while its key is held: the default) or \"press\" (one press runs it all the way)"
            ));
        }
    }
    if let Some(gate) = bd.get("tailgate") {
        let gw = format!("{wh} bed tailgate");
        if !gate.is_obj() {
            ck.bad.push(format!(
                "{bw}: \"tailgate\" must be an object: {{\"body\": the gate's drawn body, \"max_deg\"}}"
            ));
            return;
        }
        let gb = gate.g("body");
        if !is_drawn(gb) {
            ck.bad.push(format!(
                "{gw}: \"body\" must name a body marked \"drawn\": true (the gate; its node on the hinge across its top edge)"
            ));
        } else if !body.is_null() {
            let gbd = bodies.g(gb.s().unwrap_or_default());
            if gbd.is_obj() && !py_eq(gbd.g("parent"), body) {
                ck.bad.push(format!(
                    "{gw}: its body \"{}\" must have the bed's body \"{}\" as its \"parent\"",
                    py_str(gb),
                    py_str(body)
                ));
            }
        }
        if gate.has("max_deg") {
            num(gate, "max_deg", 10.0, 150.0, &gw, &mut ck.bad, true);
        }
        if gate.has("swing") && !(gate.g("swing").eq_str("free") || gate.g("swing").eq_str("tail"))
        {
            ck.bad.push(format!(
                "{gw}: \"swing\" is \"free\" (unlocked it hangs free on its hinge: the default) or \"tail\" (held shut until the body passes tail_open_deg)"
            ));
        }
        if gate.has("locked") && !matches!(gate.g("locked"), J::Bool(_)) {
            ck.bad.push(format!(
                "{gw}: \"locked\" is true (it comes locked, holding the load in) or false"
            ));
        }
    }
}

// ------------------------------------------------------------------------------------------------------------ textures

/// A picture's kind and size from its header: PNG by its IHDR, JPEG by its SOF0 / SOF2 frame. Err: why it can't be
/// used.
fn picture_info(d: &[u8]) -> Result<(u32, u32), String> {
    if d.starts_with(b"\x89PNG\r\n\x1a\n") {
        if d.len() < 33 || &d[12..16] != b"IHDR" || be32(d, 8) != 13 {
            return Err(
                "is a PNG without its IHDR header: save it again from an image program".into(),
            );
        }
        let (w, h, depth, ct) = (be32(d, 16), be32(d, 20), d[24], d[25]);
        let ok = match ct {
            0 | 2 | 6 => depth == 8 || depth == 16,
            3 => depth == 8,
            _ => false,
        };
        if !ok {
            let what = match ct {
                0 => "grey",
                2 => "RGB",
                3 => "palette",
                4 => "grey with alpha",
                6 => "RGBA",
                _ => "unknown colour type",
            };
            return Err(format!(
                "is a {depth}-bit {what} PNG: the game reads 8 or 16 bit grey, RGB or RGBA, or 8-bit palette: save it as one"
            ));
        }
        return Ok((w, h));
    }
    if d.starts_with(b"\xff\xd8") {
        let mut i = 2usize;
        while i + 4 <= d.len() {
            if d[i] != 0xff {
                i += 1;
                continue;
            }
            let m = d[i + 1];
            if m == 0xff {
                i += 1;
                continue;
            }
            if (0xd0..=0xd7).contains(&m) || m == 0x01 || m == 0x00 {
                i += 2;
                continue;
            }
            if m == 0xd9 || m == 0xda {
                break;
            }
            let len = be16(d, i + 2) as usize;
            let is_sof = (0xc0..=0xcf).contains(&m) && !matches!(m, 0xc4 | 0xc8 | 0xcc);
            if is_sof {
                if i + 10 > d.len() {
                    break;
                }
                let (p, h, w, comps) = (d[i + 4], be16(d, i + 5), be16(d, i + 7), d[i + 9]);
                if m != 0xc0 && m != 0xc2 {
                    return Err(format!(
                        "is a JPEG of a kind the game doesn't read (frame type SOF{}): save it as a baseline or progressive JPEG",
                        m - 0xc0
                    ));
                }
                if p != 8 {
                    return Err(format!(
                        "is a {p}-bit JPEG: save it as an 8-bit JPEG, or as PNG"
                    ));
                }
                if comps != 1 && comps != 3 {
                    return Err(format!(
                        "is a JPEG with {comps} colour channels (CMYK?): save it as RGB or grey"
                    ));
                }
                return Ok((w, h));
            }
            i += 2 + len;
        }
        return Err("is a JPEG with no frame header: save it again from an image program".into());
    }
    Err("isn't a PNG or a JPEG: save it as one".into())
}

fn texture_name_ok(p: &str) -> bool {
    let Some(f) = p.strip_prefix("textures/") else {
        return false;
    };
    let Some((stem, ext)) = f.rsplit_once('.') else {
        return false;
    };
    !stem.is_empty()
        && stem
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
        && (ext == "png" || ext == "jpg")
}

/// The sheet's "textures" block (spec-sheet-reference.md, "textures": baked textures). The game loads the pack all the
/// same and leaves a bad picture out, so these are warnings.
fn check_textures(s: &J, wh: &str, root: &str, files: &Files, warn: &mut Vec<String>) {
    let Some(tx) = s.get("textures") else { return };
    if !tx.is_obj() {
        warn.push(format!(
            "{wh}: \"textures\" must be an object: the machine keeps its flat colours"
        ));
        return;
    }
    let w = format!("{wh} textures");
    if let Some(m) = tx.get("mapping") {
        if !(m.eq_str("uv") || m.eq_str("box")) {
            warn.push(format!(
                "{w}: \"mapping\" is \"uv\" (the model's first UV set, the default) or \"box\" (projected from each part's sides); \"uv\" is used"
            ));
        }
    }
    num(tx, "tile_m", 0.05, 20.0, &w, warn, false);
    if let Some(m) = tx.get("normal_format") {
        if !(m.eq_str("opengl") || m.eq_str("directx")) {
            warn.push(format!(
                "{w}: \"normal_format\" is \"opengl\" (the default: glTF, Blender) or \"directx\""
            ));
        }
    }
    if let Some(m) = tx.get("materials") {
        match m.arr() {
            Some(a) if a.iter().all(|x| x.s().is_some_and(|x| !x.trim().is_empty())) => {
                if a.len() > MAX_TEX_MATERIALS {
                    warn.push(format!(
                        "{w}: \"materials\": {} names ({MAX_TEX_MATERIALS} at most): the others are left out",
                        a.len()
                    ));
                }
            }
            _ => warn.push(format!(
                "{w}: \"materials\" is a list of glTF material names (or a word in them), like [\"Body\", \"Cab\"]"
            )),
        }
    }
    // every layer: (where, the layer)
    let mut layers: Vec<(String, &J)> = Vec::new();
    match tx.get("base") {
        Some(b) if b.is_obj() && b.has("color") => layers.push((format!("{w}.base"), b)),
        _ => warn.push(format!(
            "{w}: \"base\" with its \"color\" picture is needed: the machine keeps its flat colours"
        )),
    }
    if let Some(l) = tx.get("liveries") {
        match l.arr() {
            None => warn.push(format!(
                "{w}: \"liveries\" is a list: [{{ \"id\", \"name\", \"color\" }}]"
            )),
            Some(ls) => {
                if ls.len() > MAX_LIVERIES {
                    warn.push(format!(
                        "{w}: \"liveries\": {} ({MAX_LIVERIES} at most): the others are left out",
                        ls.len()
                    ));
                }
                let mut ids = HashSet::new();
                for (i, lv) in ls.iter().take(MAX_LIVERIES).enumerate() {
                    let lw = format!("{w}.liveries[{i}]");
                    if !lv.is_obj() {
                        warn.push(format!("{lw} must be an object: {{ \"id\", \"name\", \"color\" }}; it's left out"));
                        continue;
                    }
                    let id = lv.g("id");
                    match id.s() {
                        Some(x) if id_ok(x, 1, 20) && !x.ends_with('\n') => {
                            if !ids.insert(x.to_string()) {
                                warn.push(format!(
                                    "{lw}: \"id\" \"{x}\" is another livery's too; it's left out"
                                ));
                            }
                        }
                        _ => warn.push(format!(
                            "{lw}: \"id\" is 1 to 20 of a-z 0-9 _ -; it's left out"
                        )),
                    }
                    let name_ok = lv
                        .g("name")
                        .s()
                        .is_some_and(|n| !py_strip(n).is_empty() && text_ok_str(n, 40).is_none());
                    if !name_ok {
                        warn.push(format!(
                            "{lw}: \"name\" is 1 to 40 characters of plain text; it's left out"
                        ));
                    }
                    if !lv.has("color") {
                        warn.push(format!(
                            "{lw}: \"color\" (its picture) is needed; it's left out"
                        ));
                    }
                    layers.push((lw, lv));
                }
            }
        }
    }
    for k in ["wear", "dirt"] {
        if let Some(l) = tx.get(k) {
            let lw = format!("{w}.{k}");
            if !l.is_obj() || !l.has("color") {
                warn.push(format!(
                    "{lw}: an object with its \"color\" picture; it's left out"
                ));
                continue;
            }
            num(l, "amount", 0.0, 2.0, &lw, warn, false);
            layers.push((lw, l));
        }
    }
    let mut pixels = 0.0f64;
    let mut seen: HashSet<String> = HashSet::new();
    let mut picture = |lw: &str, key: &str, p: &J, warn: &mut Vec<String>| {
        let Some(p) = p.s() else {
            warn.push(format!(
                "{lw}.{key}: name a picture, like \"textures/base_c.png\"; it's left out"
            ));
            return;
        };
        let pw = format!("{lw}.{key} \"{p}\"");
        if !texture_name_ok(p) {
            warn.push(format!(
                "{pw}: a picture is in the pack's textures/ folder, named a-z 0-9 _ - with .png or .jpg; it's left out"
            ));
            return;
        }
        let Some(data) = files.get(&format!("{root}{p}")) else {
            warn.push(format!(
                "{pw} isn't in the pack: add it, or fix the name; it's left out"
            ));
            return;
        };
        if data.len() > MAX_PICTURE {
            warn.push(format!(
                "{pw} is over {} MB: save it smaller; it's left out",
                MAX_PICTURE / 1_048_576
            ));
            return;
        }
        let (pw_, ph) = match picture_info(data) {
            Ok(wh) => wh,
            Err(why) => {
                warn.push(format!("{pw} {why}; it's left out"));
                return;
            }
        };
        let side_ok = |x: u32| x.is_power_of_two() && (4..=4096).contains(&x);
        if !side_ok(pw_) || !side_ok(ph) {
            warn.push(format!(
                "{pw} is {pw_} x {ph}: each side a power of two from 4 to 4096 (256, 512, 1024, 2048, 4096): resize it; it's left out"
            ));
            return;
        }
        if seen.insert(p.to_string()) {
            pixels += pw_ as f64 * ph as f64;
        }
    };
    for (lw, l) in &layers {
        if l.has("color") {
            picture(lw, "color", l.g("color"), warn);
        }
        for k in ["roughness", "metallic"] {
            match l.get(k) {
                None => {}
                Some(J::Str(_)) => picture(lw, k, l.g(k), warn),
                Some(_) => {
                    num(l, k, 0.0, 1.0, lw, warn, false);
                }
            }
        }
        if let Some(n) = l.get("normal") {
            picture(lw, "normal", n, warn);
        }
    }
    let mp = pixels / 1e6;
    if mp > MAX_PICTURE_MP {
        warn.push(format!(
            "{w}: {mp:.1} megapixels of pictures ({MAX_PICTURE_MP:.0} at most a machine, about seven 4K maps): make some smaller; the game leaves out the ones past that"
        ));
    }
}

// ------------------------------------------------------------------------------------------------------------ the sheet

fn check_sheet(root: &str, sn: &str, files: &Files, man: &J, ck: &mut Ck) -> Result<(), Refuse> {
    let mid0 = &sn[root.len() + "machines/".len()..sn.len() - ".json".len()];
    let wh = format!("machines/{mid0}.json");
    let wh = wh.as_str();
    let s = load_json(wh, &files[sn], MAX_SHEET, true)?;
    let s = &s;
    if s.g("sheet").eqnum() != Some(1.0) {
        ck.bad.push(format!(
            "{wh}: \"sheet\": 1 is missing (this game reads sheet version 1): write \"sheet\": 1"
        ));
    }
    let mid: String = match s.g("id").s() {
        Some(m) if id_ok(m, 4, 40) => {
            if m != mid0 {
                ck.bad.push(format!(
                    "{wh}: the file must be named after its id: rename it {m}.json, or change its \"id\""
                ));
            }
            m.to_string()
        }
        _ => {
            ck.bad
                .push(format!("{wh}: \"id\" must be 4 to 40 of a-z 0-9 _ -"));
            mid0.to_string()
        }
    };
    let kind = s.g("kind");
    if kind.eq_str("equipment") {
        return check_equipment(root, s, &mid, files, man, wh, ck);
    }
    let kind_s = kind.s().unwrap_or("");
    let kind_valid = matches!(
        kind.s(),
        Some("wheeled" | "tracked" | "attachment" | "trailer")
    );
    if !kind_valid {
        ck.bad.push(format!(
            "{wh}: \"kind\" must be \"wheeled\", \"tracked\", \"trailer\", \"attachment\" or \"equipment\""
        ));
    } else if kind_s == "trailer" {
        ck.note.push(format!(
            "{wh}: a trailer loads only with gp.packs.trailers 1 (the game's switch, off by default while trailers are new)"
        ));
    }
    let dozer = |v: &J| {
        v.s().is_some_and(|v| {
            v.to_lowercase().contains("dozer") || v.to_lowercase().contains("blade")
        })
    };
    let tool = if s.g("tool").is_obj() {
        s.g("tool")
    } else {
        &EMPTY_OBJ
    };
    if dozer(&J::Str(mid.clone())) || dozer(s.g("shelf")) || dozer(kind) || dozer(tool.g("kind")) {
        ck.bad.push(format!(
            "{wh}: dozers and dozer blades can't be made in a pack (they stay as the game ships them): make another kind of machine, and keep \"dozer\" and \"blade\" out of its id, kind and shelf"
        ));
    } else if tool.truthy() && !matches!(tool.g("kind").s(), Some("bucket" | "forks" | "hook")) {
        ck.bad.push(format!(
            "{wh}: the tool's \"kind\" must be \"bucket\", \"forks\" or \"hook\""
        ));
    }
    let midj = J::Str(mid.clone());
    if let Some(why) = check_name(s.g_or("name", &midj), 60) {
        ck.bad.push(format!("{wh}: \"name\" {why}"));
    }
    if kind_s == "attachment" {
        let fits = s.g("fits");
        if !fits.truthy() {
            ck.bad.push(format!(
                "{wh}: an attachment needs \"fits\": the machine id it goes on"
            ));
        } else {
            let needs = man.g("needs").arr().unwrap_or_default();
            if !needs
                .iter()
                .any(|nd| py_eq(if nd.is_obj() { nd.g("id") } else { nd }, fits))
            {
                ck.bad.push(format!(
                    "{wh}: fits \"{}\", but the manifest doesn't name that pack in \"needs\": add it there",
                    py_str(fits)
                ));
            }
        }
    }
    let mut machine = s.g("machine");
    if kind_s != "attachment" && !machine.is_obj() {
        ck.bad.push(format!(
            "{wh}: \"machine\" (the spec numbers, as our spec files have them) is missing: add it (copy it from an example pack and change the numbers)"
        ));
    }
    if !machine.is_obj() {
        machine = &EMPTY_OBJ;
    }
    num(s, "price", 0.0, 5e6, wh, &mut ck.bad, false);
    if kind_s != "trailer" {
        num(s, "fuel_tank_l", 1.0, 5000.0, wh, &mut ck.bad, false);
    }
    if s.has("system_pressure") {
        num(s, "system_pressure", 1e6, 35e6, wh, &mut ck.bad, true);
    }
    if s.has("pump_flow") {
        num(s, "pump_flow", 1e-5, 0.1, wh, &mut ck.bad, true);
    }
    let eng = machine.g("engine");
    if eng.is_obj() {
        // (as the game's loader: gears, reverse and final_drive are read at the top of "machine")
        for gk in ["gears", "reverse", "final_drive"] {
            if eng.has(gk) {
                ck.warn.push(format!(
                    "{wh} engine: \"{gk}\" is ignored here; put it under \"machine\""
                ));
            }
        }
        let key = if eng.has("power_w") {
            "power_w"
        } else {
            "power"
        };
        num(
            eng,
            key,
            1e3,
            2e6,
            &format!("{wh} engine"),
            &mut ck.bad,
            true,
        );
    }
    if kind_s == "wheeled" || kind_s == "tracked" {
        if !machine.has("com") {
            ck.warn.push(format!(
                "{wh}: no machine.com (centre of mass): the game places it low so it doesn't roll; set machine.com for the real thing"
            ));
        }
        if kind_s == "wheeled" && !machine.has("suspension") {
            ck.warn.push(format!(
                "{wh}: no machine.suspension: the camp pickup's springs are used; set machine.suspension for the real thing"
            ));
        }
    }
    let gears = machine.g("gears");
    let one = J::Float(1.0);
    let fd = machine.g_or("final_drive", &one);
    if !gears.is_null() || machine.has("final_drive") {
        let fd_ok = fd.num().is_some_and(|f| (1.0..=60.0).contains(&f));
        if !fd_ok {
            ck.warn.push(format!(
                "{wh}: machine.final_drive {} is the axles' ratio, 1 to 60 (the pickup's is 3.55)",
                py_repr(fd)
            ));
        }
        let mut allg: Vec<J> = gears.arr().map(|a| a.to_vec()).unwrap_or_default();
        match machine.g("reverse") {
            J::Int(i) => allg.push(J::Int(i.abs())),
            J::Float(f) if f.is_finite() => allg.push(J::Float(f.abs())),
            _ => {}
        }
        let out: Vec<String> = allg
            .iter()
            .filter(|g| !g.num().is_some_and(|g| (0.2..=20.0).contains(&g.abs())))
            .map(py_repr)
            .collect();
        if !out.is_empty() {
            ck.warn.push(format!(
                "{wh}: machine.gears / reverse {}: a gearbox ratio is 0.2 to 20 and the game clamps past that; an overall ratio (wheel to engine) belongs split: the gearbox's in \"gears\", the axles' in \"final_drive\"",
                out.join(", ")
            ));
        }
        if fd_ok {
            let f = fd.num().unwrap_or(1.0);
            let overall: Vec<f64> = allg
                .iter()
                .filter_map(|g| g.num())
                .filter(|g| *g != 0.0)
                .map(|g| g.abs() * f)
                .collect();
            if let Some(mx) = overall.iter().cloned().reduce(f64::max) {
                if !(2.0..=400.0).contains(&mx) {
                    ck.warn.push(format!(
                        "{wh}: the lowest gear overall (gear x final_drive) is {mx:.1}: real machines are about 3 (a car) to 300 (a loader's first)"
                    ));
                }
            }
        }
    }

    // the mesh
    let empty_s = J::Str(String::new());
    let mesh = s.g_or("mesh", &empty_s);
    let mesh = match mesh.s() {
        Some(m) if name_ok(m).is_none() && m.to_lowercase().ends_with(".glb") => m,
        _ => {
            return Err(format!(
                "{wh}: \"mesh\" must name a .glb inside the pack (meshes/<id>.glb)"
            ))
        }
    };
    let Some(glb) = files.get(&format!("{root}{mesh}")) else {
        return Err(format!(
            "{wh}: {mesh} isn't in the pack: add it, or fix the name in \"mesh\""
        ));
    };
    let gw = format!("{wh}: {mesh}");
    let (g, binlen) = glb_parse(glb, &gw)?;
    let parent = glb_check(&g, binlen, &gw, &mut ck.bad)?;
    let nodes = g.g("nodes").arr().unwrap_or_default();
    let mut names: HashMap<String, usize> = HashMap::new();
    let mut name_order: Vec<String> = Vec::new();
    for n in nodes {
        if let Some(nm) = n.g("name").s() {
            let c = names.entry(nm.to_string()).or_insert(0);
            if *c == 0 {
                name_order.push(nm.to_string());
            }
            *c += 1;
        }
    }
    let there = |n: &J| n.s().is_some_and(|n| names.contains_key(n));
    let places = Places::new(nodes, &parent);
    for k in &places.order {
        let (p, _, nm) = &places.by[k];
        if p.iter().map(|x| x.abs()).fold(0.0, f64::max) > MAX_EXTENT_M {
            ck.bad.push(format!(
                "{wh}: node \"{}\" is over {MAX_EXTENT_M:.0} m from the middle: move it in, or apply the scale (Ctrl+A in Blender; the model is in metres)",
                py_str(nm)
            ));
            break;
        }
    }

    // bodies
    let bodies_j = s.g("bodies");
    let bodies = match bodies_j.obj() {
        Some(b) if !b.is_empty() => b,
        _ => {
            return Err(format!(
                "{wh}: \"bodies\" is missing (at least the main body, by its node name in the .glb)"
            ))
        }
    };
    if bodies.len() > MAX_BODIES {
        ck.bad.push(format!(
            "{wh}: {} bodies (at most {MAX_BODIES}): join parts that move together into one body",
            bodies.len()
        ));
    }
    let (mut roots, mut drawn, mut body_kg) = (0usize, HashSet::<String>::new(), 0.0f64);
    for (bn, bd) in bodies {
        let bw = format!("{wh} body {bn}");
        if !bd.is_obj() {
            ck.bad.push(format!(
                "{bw}: must be {{ \"mass_kg\": ..., \"parent\": ... }}"
            ));
            continue;
        }
        match names.get(bn) {
            None => ck.bad.push(format!(
                "{bw}: no node of that name in {mesh}: use the object's name from the .glb (Blender's outliner)"
            )),
            Some(&k) if k > 1 => ck.bad.push(format!(
                "{bw}: {k} nodes in {mesh} have that name (one only): rename the others"
            )),
            _ => {}
        }
        let dr = bd.g("drawn");
        let dr_ok = matches!(dr, J::Null | J::Bool(_)) || matches!(dr.eqnum(), Some(0.0 | 1.0));
        if !dr_ok {
            ck.bad.push(format!("{bw}: \"drawn\" is true or false"));
        }
        if matches!(dr, J::Bool(true)) {
            drawn.insert(bn.clone());
            if bd.has("mass_kg") && bd.g("parent").truthy() {
                ck.bad.push(format!(
                    "{bw}: it's drawn only, so it carries no mass_kg: put its mass in the body it hangs on (\"{}\")",
                    py_str(bd.g("parent"))
                ));
            }
        } else {
            let kg = num(bd, "mass_kg", 0.001, 500000.0, &bw, &mut ck.bad, true);
            if let Some(kg) = kg {
                if kg < 5.0 {
                    ck.warn.push(format!(
                        "{bw}: {kg:.1} kg is raised to 5 kg (lighter bodies make the solver shake)"
                    ));
                }
                body_kg += kg.max(5.0);
            }
        }
        let p = bd.g("parent");
        if !p.truthy() {
            roots += 1;
            if drawn.contains(bn) {
                ck.bad.push(format!(
                    "{bw}: the main body can't be \"drawn\" (it must be physics): take \"drawn\" off it"
                ));
            }
        } else if !in_keys(bodies_j, p) {
            ck.bad.push(format!(
                "{bw}: its parent \"{}\" isn't one of the bodies: name one of the \"bodies\" there",
                py_str(p)
            ));
        } else if p.eq_str(bn) {
            ck.bad.push(format!(
                "{bw}: it can't be its own parent: name the body it hangs on"
            ));
        }
    }
    if roots != 1 {
        ck.bad.push(format!(
            "{wh}: exactly one body must have no parent (the main body); {roots} have none: {}",
            if roots == 0 {
                "give the main body no \"parent\""
            } else {
                "give every other body a \"parent\""
            }
        ));
    }
    if (kind_s == "wheeled" || kind_s == "tracked")
        && !machine.has("mass")
        && 0.0 < body_kg
        && body_kg < 300.0
    {
        ck.warn.push(format!(
            "{wh}: the bodies come to {body_kg:.0} kg and machine.mass isn't given: the game uses 300 kg; set machine.mass for the real thing"
        ));
    }
    for (bn, _) in bodies {
        let bj = J::Str(bn.clone());
        if body_ancestors(bodies_j, &bj).iter().any(|a| py_eq(a, &bj)) {
            ck.bad.push(format!(
                "{wh}: the bodies' parents go round in a loop at {bn}: each body's parents must lead up to the main body"
            ));
            break;
        }
    }
    let empty = J::Arr(vec![]);
    let meshes = g.g("meshes").arr().unwrap_or_default();
    let acc = g.g_or("accessors", &empty).arr().unwrap_or_default();
    let mut tris: i64 = 0;
    for (b, _) in bodies {
        let Some(n) = nodes.iter().find(|n| n.g("name").eq_str(b)) else {
            continue;
        };
        let Some(mi) = n.get("mesh").and_then(|m| m.pyint()) else {
            continue;
        };
        for p in meshes[mi as usize]
            .g_or("primitives", &empty)
            .arr()
            .unwrap_or_default()
        {
            let k = if p.has("indices") {
                p.g("indices")
            } else {
                p.g("attributes").g("POSITION")
            };
            let Some(a) = k.pyint().and_then(|k| acc.get(k as usize)) else {
                return Err(
                    "check_pack couldn't check it (KeyError: 'POSITION'): an internal error in check_pack, please report it"
                        .into(),
                );
            };
            tris += a.g("count").pyint().unwrap_or(0).div_euclid(3);
        }
    }
    if tris > MAX_TRIS {
        ck.bad.push(format!(
            "{wh}: {} triangles (a machine may have {}): use fewer (fewer segments on curved parts, fewer small details)",
            commas(tris),
            commas(MAX_TRIS)
        ));
    }
    let is_drawn = |j: &J| j.s().is_some_and(|x| drawn.contains(x));
    let physics = |j: &J| in_keys(bodies_j, j) && !is_drawn(j);

    // pins
    let mut pins = s.g_or("pins", &EMPTY_OBJ);
    if !pins.is_obj() {
        ck.bad.push(format!("{wh}: \"pins\" must be an object"));
        pins = &EMPTY_OBJ;
    }
    let mut child_pin: HashMap<String, String> = HashMap::new();
    for (pn, pin) in pins.obj().unwrap_or_default() {
        let pw = format!("{wh} pin {pn}");
        if !pin.is_obj()
            || !in_keys(bodies_j, pin.g("parent"))
            || !in_keys(bodies_j, pin.g("child"))
        {
            ck.bad.push(format!(
                "{pw}: \"parent\" and \"child\" must name two of the bodies"
            ));
            continue;
        }
        let (pa, ch) = (pin.g("parent"), pin.g("child"));
        let chs = ch.s().unwrap_or_default();
        match names.get(pn) {
            None => ck.bad.push(format!(
                "{pw}: no node of that name in {mesh} (put an empty at the pin)"
            )),
            Some(&k) if k > 1 => ck.bad.push(format!(
                "{pw}: {k} nodes in {mesh} have that name (one only): rename the others"
            )),
            _ => {}
        }
        if is_drawn(pa) || is_drawn(ch) {
            ck.bad.push(format!(
                "{pw}: a pin joins physics bodies, not \"drawn\" ones: pin the bodies they hang on"
            ));
        }
        if py_eq(pa, ch) {
            ck.bad.push(format!(
                "{pw}: its parent and child are the same body: name the two bodies it joins"
            ));
        } else if body_ancestors(bodies_j, pa).iter().any(|a| py_eq(a, ch)) {
            ck.bad.push(format!(
                "{pw}: its child {chs} is above its parent {} in the bodies (the child hangs on the parent): swap them",
                py_str(pa)
            ));
        }
        if let Some(other) = child_pin.get(chs) {
            ck.bad.push(format!(
                "{pw}: {chs} is already turned by pin {other} (one pin a body): take one of the two pins out"
            ));
        }
        child_pin
            .entry(chs.to_string())
            .or_insert_with(|| pn.clone());
        let y = J::Str("y".into());
        let axis = pin.g_or("axis", &y);
        if !(axis.eq_str("x") || axis.eq_str("y") || axis.eq_str("z")) {
            ck.bad
                .push(format!("{pw}: \"axis\" is \"x\", \"y\" or \"z\""));
        }
        let lim = pin.g("limits_deg");
        if !lim.is_null() {
            let l: Option<Vec<f64>> = lim.arr().filter(|a| a.len() == 2).and_then(|a| {
                a.iter()
                    .map(|v| v.num().filter(|v| (-360.0..=360.0).contains(v)))
                    .collect()
            });
            match l {
                None => ck.bad.push(format!(
                    "{pw}: \"limits_deg\" is [low, high], two numbers from -360 to 360"
                )),
                Some(l) if l[0] >= l[1] => ck.bad.push(format!(
                    "{pw}: \"limits_deg\" [{}, {}]: the low end first",
                    fmt_g(l[0]),
                    fmt_g(l[1])
                )),
                _ => {}
            }
        }
        if pin.has("roll_deg") {
            num(pin, "roll_deg", 0.0, 30.0, &pw, &mut ck.bad, true);
            if !axis.eq_str("z") && pin.g("roll_deg").num().is_some_and(|r| r > 0.0) {
                ck.warn.push(format!(
                    "{pw}: \"roll_deg\" is for an articulated machine's steering hinge (\"axis\": \"z\"); it's ignored here"
                ));
            }
        }
    }

    // a lever's own controls
    check_levers(s, wh, ck);

    // cylinders
    let mut cyls = s.g_or("cylinders", &EMPTY_OBJ);
    if !cyls.is_obj() {
        ck.bad
            .push(format!("{wh}: \"cylinders\" must be an object"));
        cyls = &EMPTY_OBJ;
    }
    let parent_of = |node: &J| -> J {
        if let Some(b) = node.s().and_then(|n| bodies_j.get(n)) {
            return if b.is_obj() {
                b.g("parent").clone()
            } else {
                J::Null
            };
        }
        places.on(node)
    };
    let mut by_pin_lever: Vec<((String, String), Vec<String>)> = Vec::new();
    let mut rev: HashMap<String, bool> = HashMap::new();
    for (cn, c) in cyls.obj().unwrap_or_default() {
        let cw = format!("{wh} cylinder {cn}");
        if !c.is_obj() {
            ck.bad.push(format!("{cw}: must be an object"));
            continue;
        }
        let bad = &mut ck.bad;
        let bore = num(c, "bore", 0.01, 0.6, &cw, bad, true);
        let rod = num(c, "rod", 0.005, 0.5, &cw, bad, true);
        let cl = num(c, "closed", 0.05, 8.0, &cw, bad, true);
        let st = num(c, "stroke", 0.01, 6.0, &cw, bad, true);
        if let (Some(bore), Some(rod)) = (bore, rod) {
            if rod >= bore {
                bad.push(format!("{cw}: the rod must be thinner than the bore"));
            }
        }
        if let (Some(cl), Some(st)) = (cl, st) {
            if st > cl * 1.1 {
                ck.warn.push(format!(
                    "{cw}: a {st:.2} m stroke out of a {cl:.2} m closed length is longer than real cylinders go"
                ));
            }
        }
        let bad = &mut ck.bad;
        if let Some(k) = c.get("count") {
            if !matches!(k, J::Int(1..=4)) {
                bad.push(format!("{cw}: \"count\" is a whole number from 1 to 4"));
            }
        }
        if c.has("spool_flow") {
            num(c, "spool_flow", 1e-6, 0.1, &cw, bad, false);
        }
        let (a, b) = (c.g("from"), c.g("to"));
        if !there(a) || !there(b) {
            bad.push(format!(
                "{cw}: \"from\" and \"to\" must name its two end nodes in the .glb (CYL_..._A, CYL_..._B)"
            ));
            continue;
        }
        for k in ["barrel", "rod_mesh"] {
            let v = c.g(k);
            if !v.is_null() && !there(v) {
                bad.push(format!("{cw}: \"{k}\" names a node that isn't in the .glb: add the empty, or fix the name"));
            }
        }
        let fb = if c.g("from_body").truthy() {
            c.g("from_body").clone()
        } else if c.g("barrel").truthy() {
            parent_of(c.g("barrel"))
        } else {
            places.on(a)
        };
        let tb = if c.g("to_body").truthy() {
            c.g("to_body").clone()
        } else if c.g("rod_mesh").truthy() {
            parent_of(c.g("rod_mesh"))
        } else {
            places.on(b)
        };
        if !physics(&fb) || !physics(&tb) || py_eq(&fb, &tb) {
            bad.push(format!(
                "{cw}: its ends must ride two different physics bodies (now \"{}\" and \"{}\": parent the end nodes to them, or give from_body / to_body)",
                py_str(&fb),
                py_str(&tb)
            ));
            continue;
        }
        let pins_o = pins.obj().unwrap_or_default();
        let pn = pins_o
            .iter()
            .find(|(_, v)| v.is_obj() && py_eq(v.g("child"), &tb))
            .or_else(|| {
                pins_o
                    .iter()
                    .find(|(_, v)| v.is_obj() && py_eq(v.g("child"), &fb))
            })
            .map(|(k, _)| k.clone());
        if pn.is_none() {
            bad.push(format!(
                "{cw}: no pin turns it (no pin has \"{}\" or \"{}\" as its child): add the pin it works",
                py_str(&tb),
                py_str(&fb)
            ));
        }
        let lv = c.g("lever").s().filter(|l| {
            !l.is_empty() && l.chars().count() <= 24 && !l.contains(' ') && *l == l.to_lowercase()
        });
        if lv.is_none() {
            bad.push(format!(
                "{cw}: \"lever\" must name the control that works it: lower case, no spaces (\"boom\", \"bucket\", \"steer\", \"aux1\")"
            ));
        }
        if c.has("reverse") && !matches!(c.g("reverse"), J::Bool(_)) {
            bad.push(format!("{cw}: \"reverse\" is true or false"));
        }
        rev.insert(cn.clone(), matches!(c.g("reverse"), J::Bool(true)));
        let pair = c.g("pair");
        if !(pair.is_null() || pair.eq_str("parallel") || pair.eq_str("crosswise")) {
            bad.push(format!("{cw}: \"pair\" is \"parallel\" or \"crosswise\""));
        }
        if let (Some(pn), Some(lv)) = (&pn, lv) {
            let key = (pn.clone(), lv.to_string());
            match by_pin_lever.iter_mut().find(|(k, _)| *k == key) {
                Some((_, v)) => v.push(cn.clone()),
                None => by_pin_lever.push((key, vec![cn.clone()])),
            }
        }
        if let (Some(pa_), Some(pb_), Some(cl), Some(st)) = (places.at(a), places.at(b), cl, st) {
            let ln = dist(pa_, pb_);
            if !(cl - 0.005 <= ln && ln <= cl + st + 0.005) {
                bad.push(format!(
                    "{cw}: {ln:.3} m pin to pin in the file, outside its {cl:.3}-{:.3} m: move its end nodes, or change \"closed\" and \"stroke\"",
                    cl + st
                ));
            }
        }
    }
    for ((pn, lv), cs) in &by_pin_lever {
        let rv: Vec<&String> = cs
            .iter()
            .filter(|c| rev.get(*c).copied().unwrap_or(false))
            .collect();
        if !rv.is_empty() && rv.len() != cs.len() {
            ck.warn.push(format!(
                "{wh}: \"reverse\" is on {} but not on every cylinder working {pn} from lever \"{lv}\": it means nothing unless the whole pair carries it",
                rv.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
            ));
        }
        if cs.len() > 2 {
            ck.bad.push(format!(
                "{wh}: {} cylinders turn one pin on one lever ({}): at most a pair: take the others out",
                cs.len(),
                cs.join(", ")
            ));
        }
        if cs.len() == 1 && cyls.g(&cs[0]).has("pair") {
            ck.bad.push(format!(
                "{wh} cylinder {}: \"pair\" is set, but no other cylinder turns its pin on its lever: take \"pair\" out, or add its partner",
                cs[0]
            ));
        }
    }

    // tracks
    let tr = s.g("tracks");
    if tr.is_obj() {
        let tw = format!("{wh} tracks");
        let named: Vec<&J> = ["front", "rear"]
            .iter()
            .flat_map(|k| tr.g(k).arr().unwrap_or_default().iter())
            .collect();
        if named.len() < 2
            || !named
                .iter()
                .all(|v| v.s().is_some_and(|v| v.starts_with("TRACK_")))
        {
            ck.bad.push(format!(
                "{tw}: name its track nodes (TRACK_FrontL, TRACK_FrontR, TRACK_RearL, TRACK_RearR)"
            ));
        }
        for v in &named {
            if v.s().is_some() && !there(v) {
                ck.bad.push(format!(
                    "{tw}: \"{}\" isn't a node in the .glb: add the empty, or fix the name",
                    py_str(v)
                ));
            }
        }
        if tr.has("belly") {
            ck.warn.push(format!(
                "{tw}: \"belly\" goes under \"machine\": {{ \"tracks\": {{ \"belly\": [...] }} }}; here it's ignored"
            ));
        }
        num(tr, "power_w", 1e3, 2e6, &tw, &mut ck.bad, false);
        num(tr, "tractive_n", 1e2, 2e6, &tw, &mut ck.bad, false);
        let sp = tr.g("speeds_kmh");
        if !sp.is_null()
            && !sp.arr().is_some_and(|a| {
                !a.is_empty()
                    && a.iter()
                        .all(|v| v.num().is_some_and(|v| v > 0.0 && v <= 60.0))
            })
        {
            ck.bad.push(format!(
                "{tw}: \"speeds_kmh\" is a list of speeds over 0 and up to 60 km/h"
            ));
        }
        // what's drawn of them: a shoe, the wheels that turn
        let drawn_body = |key: &str, b: &J, bad: &mut Vec<String>| -> bool {
            if b.s().is_some_and(|n| {
                drawn.contains(n) && bodies_j.g(n).is_obj() && bodies_j.g(n).g("parent").truthy()
            }) {
                return true;
            }
            bad.push(format!(
                "{tw}: \"{key}\" must name a body marked \"drawn\": true with a \"parent\" (\"{}\")",
                py_str(b)
            ));
            false
        };
        if let Some(lm) = tr.get("link_mesh") {
            if drawn_body("link_mesh", lm, &mut ck.bad) {
                // (the last node of a name, as Python's dict keeps it)
                let at = nodes.iter().rposition(|n| py_eq(n.g("name"), lm));
                let t = match at {
                    Some(i) => shoe_tris(&g, nodes, bodies_j, i, 0),
                    None => 0,
                };
                if t > MAX_LINK_TRIS {
                    ck.bad.push(format!(
                        "{tw}: the link \"{}\" has {t} triangles (at most {MAX_LINK_TRIS}: it's drawn up to {} times): use fewer",
                        py_str(lm),
                        2 * MAX_LINKS
                    ));
                }
            }
        }
        if tr
            .get("default_shoe")
            .is_some_and(|d| !matches!(d, J::Bool(_)))
        {
            ck.bad
                .push(format!("{tw}: \"default_shoe\" is true or false"));
        }
        if let Some(n) = tr.get("link_count") {
            if !n.num().is_some_and(|n| {
                n == n.trunc() && (MIN_LINKS as f64..=MAX_LINKS as f64).contains(&n)
            }) {
                ck.bad.push(format!(
                    "{tw}: \"link_count\" is a whole number of links a side, {MIN_LINKS} to {MAX_LINKS}"
                ));
            }
        }
        if tr.has("link_mesh") {
            num(tr, "pitch", 0.02, 1.0, &tw, &mut ck.bad, false);
        }
        for key in ["sprocket", "idler", "rollers"] {
            if let Some(l) = tr.get(key) {
                match l.arr() {
                    Some(a) if !a.is_empty() => {
                        for b in a {
                            drawn_body(key, b, &mut ck.bad);
                        }
                    }
                    _ => ck.bad.push(format!(
                        "{tw}: \"{key}\" is a list of bodies marked \"drawn\""
                    )),
                }
            }
        }
    } else if kind_s == "tracked" {
        ck.bad
            .push(format!("{wh}: a tracked machine needs \"tracks\""));
    }
    let mt = machine.g("tracks");
    if let Some(bl) = mt.get("belly") {
        let ok = bl
            .arr()
            .filter(|a| a.len() == 3)
            .and_then(|a| a.iter().map(|v| v.num()).collect::<Option<Vec<f64>>>());
        let ok = ok.is_some_and(|b| {
            (0.0..=25.0).contains(&b[0])
                && (0.0..=25.0).contains(&b[1])
                && (0.0..=5.0).contains(&b[2])
        });
        if !ok {
            ck.bad.push(format!(
                "{wh} machine.tracks: \"belly\" is [length, width, clearance] in m: length and width 0-25, clearance 0-5"
            ));
        }
    }

    // coupler, tool
    let cp = s.g("coupler");
    if !cp.is_null() {
        let named = |n: &J| n.s().is_some_and(|x| x.starts_with("COUPLER_")) && there(n);
        if !cp.is_obj() || cp.has("pins") == cp.has("plate") {
            ck.bad.push(format!(
                "{wh} coupler: give either \"pins\" (its two COUPLER_ nodes) or \"plate\" (one COUPLER_ node)"
            ));
        } else if let Some(ps) = cp.get("pins") {
            match ps.arr().filter(|a| a.len() == 2 && a.iter().all(named)) {
                None => ck.bad.push(format!(
                    "{wh} coupler: \"pins\" must name two COUPLER_ nodes in the .glb"
                )),
                Some(ps) => {
                    if let (Some(a), Some(b)) = (places.at(&ps[0]), places.at(&ps[1])) {
                        ck.note
                            .push(format!("{mid}: coupler pins {:.4} m apart", dist(a, b)));
                    }
                }
            }
        } else if !named(cp.g("plate")) {
            ck.bad.push(format!(
                "{wh} coupler: \"plate\" must name a COUPLER_ node in the .glb"
            ));
        }
    }
    for n in tool.g("edge").arr().unwrap_or_default() {
        if !there(n) {
            ck.bad.push(format!(
                "{wh}: the tool names \"{}\", but the .glb has no node of that name: add the empty, or fix the name",
                py_str(n)
            ));
        }
    }

    // wheels
    let mut wheels: &[J] = &[];
    match s.g("wheels") {
        J::Null => {
            if kind_s == "wheeled" || kind_s == "trailer" {
                ck.bad.push(format!(
                    "{wh}: a {} needs \"wheels\"",
                    if kind_s == "trailer" {
                        "trailer"
                    } else {
                        "wheeled machine"
                    }
                ));
            }
        }
        J::Arr(a) => wheels = a,
        _ => ck.bad.push(format!("{wh}: \"wheels\" must be a list")),
    }
    if wheels.len() > MAX_WHEELS {
        ck.bad.push(format!(
            "{wh}: {} wheels (at most {MAX_WHEELS}): take some out",
            wheels.len()
        ));
        wheels = &[];
    }
    for w in wheels {
        let node = if w.is_obj() { w.g("node") } else { &NULL };
        if !there(node) {
            ck.bad.push(format!(
                "{wh}: a wheel's \"node\" must name its centre node in the .glb (WHL_...)"
            ));
            continue;
        }
        let nd = node.s().unwrap_or_default();
        if !nd.starts_with("WHL_") || bodies_j.has(nd) {
            ck.bad.push(format!(
                "{wh} wheel {nd}: its \"node\" is the wheel's centre, a WHL_ place, not a body: name the WHL_ empty there"
            ));
        }
        let wm = w.g("mesh");
        if !wm.is_null() {
            if !in_keys(bodies_j, wm) {
                ck.bad.push(format!(
                    "{wh} wheel {nd}: \"mesh\" must name one of the bodies"
                ));
            } else if !is_drawn(wm) {
                ck.bad.push(format!(
                    "{wh} wheel {nd}: its mesh body \"{}\" isn't marked \"drawn\": true (a wheel's mesh is drawn only, not physics): add \"drawn\": true to that body",
                    py_str(wm)
                ));
            }
        }
        let fr = w.g("frame");
        if !fr.is_null() {
            let on = places.on(node);
            if !in_keys(bodies_j, fr) {
                ck.bad.push(format!(
                    "{wh} wheel {nd}: its frame \"{}\" isn't a body: name one of the \"bodies\"",
                    py_str(fr)
                ));
            } else if !(on.is_null() || py_eq(&on, fr)) {
                ck.bad.push(format!(
                    "{wh} wheel {nd} sits on {}, not on its frame {}: parent the {nd} node to {} in Blender",
                    py_str(&on),
                    py_str(fr),
                    py_str(fr)
                ));
            }
        }
    }

    // seat, lamps
    let seat = s.g("seat");
    if seat.is_obj() {
        for k in ["node", "camera", "exit"] {
            if let Some(v) = seat.get(k) {
                if !there(v) {
                    ck.bad.push(format!(
                        "{wh} seat: \"{k}\" names \"{}\", which isn't a node in the .glb: add the empty, or fix the name",
                        py_str(v)
                    ));
                }
            }
        }
    } else if kind_s != "attachment" && kind_s != "trailer" {
        ck.bad.push(format!(
            "{wh}: a machine needs a \"seat\" (its node, camera and exit)"
        ));
    }
    if kind_s == "trailer" && wheels.len() < 2 {
        ck.bad
            .push(format!("{wh}: a trailer needs at least two wheels"));
    }
    check_hitch_and_bed(s, kind, wh, &there, bodies_j, &drawn, ck);
    for l in s.g("lamps").arr().unwrap_or_default() {
        if !(l.is_obj() && there(l.g("node"))) {
            ck.bad.push(format!(
                "{wh}: a lamp's \"node\" must name a node in the .glb (LAMP_...)"
            ));
        }
    }
    check_actions(s, wh, &there, ck);

    // places named twice in the file
    for nm in &name_order {
        let k = names[nm];
        if k > 1 && PLACES.iter().any(|p| nm.starts_with(p)) {
            ck.bad.push(format!(
                "{wh}: {k} nodes in {mesh} are named \"{nm}\" (a place is one node): rename the others"
            ));
        }
    }

    // aero
    let aero = s.g("aero");
    if !aero.is_null() {
        if !aero.is_obj() {
            ck.bad.push(format!("{wh}: \"aero\" must be an object"));
        } else {
            let surf = aero.g_or("surfaces", &empty).arr().unwrap_or_default();
            let thr = aero.g_or("thrust", &empty).arr().unwrap_or_default();
            if surf.len() > 16 || thr.len() > 8 {
                ck.bad.push(format!(
                    "{wh}: aero: {} surfaces and {} thrust units, 16 and 8 at most: take some out",
                    surf.len(),
                    thr.len()
                ));
            }
            let mut area = 0.0;
            for (i, a) in surf.iter().enumerate() {
                let (zero, five) = (J::Int(0), J::Int(5));
                let ar = if a.is_obj() {
                    a.g_or("area_m2", &zero)
                } else {
                    &zero
                };
                let ls = if a.is_obj() {
                    a.g_or("lift_slope", &five)
                } else {
                    &five
                };
                match ar.num().filter(|x| (0.01..=200.0).contains(x)) {
                    None => ck.bad.push(format!(
                        "{wh}: aero.surfaces[{i}]: area_m2 must be 0.01 to 200"
                    )),
                    Some(x) => area += x,
                }
                if !ls.num().is_some_and(|x| (1.0..=7.0).contains(&x)) {
                    ck.bad.push(format!(
                        "{wh}: aero.surfaces[{i}]: lift_slope must be 1 to 7 per radian"
                    ));
                }
            }
            if area > 400.0 {
                ck.bad.push(format!(
                    "{wh}: aero: {area:.0} m2 of surfaces, 400 at most: make them smaller"
                ));
            }
            let pw: f64 = thr
                .iter()
                .filter(|a| a.is_obj())
                .filter_map(|a| a.g_or("power_w", &J::Int(0)).num())
                .sum();
            if pw > 2e6 {
                ck.bad
                    .push(format!("{wh}: aero: over 2 MW of thrust power: lower it"));
            }
            for a in surf.iter().chain(thr) {
                let n = if a.is_obj() { a.g("node") } else { &NULL };
                if !places.has(n) {
                    ck.bad.push(format!(
                        "{wh}: aero names \"{}\", but the .glb has no node of that name: add the empty, or fix the name",
                        py_str(n)
                    ));
                } else if !in_keys(bodies_j, &places.on(n)) {
                    ck.bad.push(format!(
                        "{wh}: aero node \"{}\" isn't under a body: parent it to one of the \"bodies\" in Blender",
                        py_str(n)
                    ));
                }
            }
        }
    }

    // beyond check_pack.py: the reference's other blocks, as warnings
    check_extras(s, wh, &g, mesh, &names, &there, bodies_j, &drawn, pins, ck);
    check_textures(s, wh, root, files, &mut ck.warn);

    ck.summary.push(format!(
        "{mid}: {} bodies, {} triangles, {} wheels, {} nodes",
        bodies.len(),
        commas(tris),
        wheels.len(),
        nodes.len()
    ));
    Ok(())
}

/// What spec-sheet-reference.md says of `steering_wheel`, `ramps`, `winch`, `tiedowns`, `UCX_` shapes and the .glb's
/// extensions, which check_pack.py doesn't read: warnings, so its errors stay the Python's.
#[allow(clippy::too_many_arguments)]
fn check_extras(
    s: &J,
    wh: &str,
    g: &J,
    mesh: &str,
    names: &HashMap<String, usize>,
    there: &dyn Fn(&J) -> bool,
    bodies: &J,
    drawn: &HashSet<String>,
    pins: &J,
    ck: &mut Ck,
) {
    let warn = &mut ck.warn;
    let named = |j: &J, pre: &str| j.s().is_some_and(|x| x.starts_with(pre)) && there(j);
    if let Some(sw) = s.get("steering_wheel") {
        let w = format!("{wh} steering_wheel");
        if !sw.is_obj() {
            warn.push(format!(
                "{w}: must be an object: {{ \"body\": the wheel's drawn body, \"turns\" }}"
            ));
        } else {
            let b = sw.g("body");
            if !(in_keys(bodies, b) && b.s().is_some_and(|x| drawn.contains(x))) {
                warn.push(format!(
                    "{w}: \"body\" must name a body marked \"drawn\": true (the wheel, its node at the hub); it doesn't turn"
                ));
            }
            num(sw, "turns", 0.25, 4.0, &w, warn, false);
        }
    }
    if let Some(r) = s.get("ramps") {
        let w = format!("{wh} ramps");
        if !r.is_obj() {
            warn.push(format!(
                "{w}: must be an object: {{ \"pins\": [\"PIN_...\"], \"lever\": \"ramps\" }}"
            ));
        } else {
            let rl = J::Str("ramps".into());
            let lever = r.g_or("lever", &rl);
            if lever.s().is_none() {
                warn.push(format!(
                    "{w}: \"lever\" is the ramps' motors' lever (default \"ramps\")"
                ));
            }
            match r.g("pins").arr().filter(|a| (1..=4).contains(&a.len())) {
                None => warn.push(format!(
                    "{w}: \"pins\" is a list of 1 to 4 of the \"pins\" the ramps hang on"
                )),
                Some(ps) => {
                    for p in ps {
                        if !in_keys(pins, p) {
                            warn.push(format!("{w}: \"{}\" isn't one of the \"pins\"", py_str(p)));
                        } else if !py_eq(
                            pins.g(p.s().unwrap_or_default()).g("motor").g("lever"),
                            lever,
                        ) {
                            warn.push(format!(
                                "{w}: pin {} needs a \"motor\" on the ramps' lever \"{}\"",
                                py_str(p),
                                py_str(lever)
                            ));
                        }
                    }
                }
            }
        }
    }
    if let Some(wn) = s.get("winch") {
        let w = format!("{wh} winch");
        if !wn.is_obj() {
            warn.push(format!("{w}: must be an object: {{ \"node\": \"WINCH_...\", \"pull_kn\", \"rope_m\", \"speed_mps\" }}"));
        } else {
            if !named(wn.g("node"), "WINCH_") {
                warn.push(format!(
                    "{w}: \"node\" must name the drum's WINCH_ node in the .glb"
                ));
            }
            num(wn, "pull_kn", 1.0, 300.0, &w, warn, false);
            num(wn, "rope_m", 2.0, 60.0, &w, warn, false);
            num(wn, "speed_mps", 0.02, 0.6, &w, warn, false);
        }
    }
    if let Some(td) = s.get("tiedowns") {
        let w = format!("{wh} tiedowns");
        let rings = td.g("rings").arr().filter(|a| (4..=16).contains(&a.len()));
        match rings {
            None => warn.push(format!(
                "{w}: \"rings\" is a list of 4 to 16 TIE_ nodes (the D-rings on the deck's edges)"
            )),
            Some(rs) => {
                for r in rs {
                    if !named(r, "TIE_") {
                        warn.push(format!(
                            "{w}: \"{}\" must name a TIE_ node in the .glb",
                            py_str(r)
                        ));
                    }
                }
            }
        }
    }
    // collision shapes: UCX_<Body>_NN, 32 a body
    let mut ucx: Vec<(String, usize)> = Vec::new();
    for (nm, k) in names {
        let Some(rest) = nm.strip_prefix("UCX_") else {
            continue;
        };
        let body = match rest.rsplit_once('_') {
            Some((b, nn)) if !nn.is_empty() && nn.bytes().all(|c| c.is_ascii_digit()) => b,
            _ => rest,
        };
        match ucx.iter_mut().find(|(b, _)| b == body) {
            Some((_, c)) => *c += k,
            None => ucx.push((body.to_string(), *k)),
        }
    }
    ucx.sort();
    for (b, c) in ucx {
        if c > MAX_UCX {
            warn.push(format!(
                "{wh}: {c} collision shapes for {b} in {mesh} (UCX_{b}_NN, {MAX_UCX} at most a body): join some; the game uses the first {MAX_UCX}"
            ));
        }
    }
    // compressed meshes
    let mut exts: Vec<&str> = Vec::new();
    for k in ["extensionsRequired", "extensionsUsed"] {
        for e in g.g(k).arr().unwrap_or_default() {
            if let Some(e) = e.s() {
                if matches!(
                    e,
                    "KHR_draco_mesh_compression"
                        | "EXT_meshopt_compression"
                        | "KHR_meshopt_compression"
                ) && !exts.contains(&e)
                {
                    exts.push(e);
                }
            }
        }
    }
    for e in exts {
        warn.push(format!(
            "{wh}: {mesh} uses {e} (compressed meshes), which the game doesn't read: export it again with compression off"
        ));
    }
}

fn check(bytes: &[u8], ck: &mut Ck) -> Result<(), Refuse> {
    let files = read_zip(bytes, ck)?;
    let tops: Vec<&String> = files
        .keys()
        .filter(|n| {
            n.ends_with("manifest.json")
                && n.matches('/').count() <= 1
                && n.rsplit('/').next() == Some("manifest.json")
        })
        .collect();
    if tops.len() != 1 {
        ck.bad.push(if tops.is_empty() {
            "no manifest.json at the top of the zip or one folder down: zip the pack's folder, with manifest.json in it".into()
        } else {
            format!("{} manifest.json files (a pack has one): take the others out", tops.len())
        });
        return Ok(());
    }
    let root = &tops[0][..tops[0].len() - "manifest.json".len()];
    let man = load_json("manifest.json", &files[tops[0]], 64 * 1024, true)?;
    check_manifest(&man, &mut ck.bad);
    // (the pack's picture for the website and the in-game list: preview.png beside manifest.json)
    match files.get(&format!("{root}preview.png")) {
        None => ck.warn.push(
            "no preview.png beside manifest.json (the pack's picture, about 512 x 512): the game takes the pack without one, but the website won't"
                .into(),
        ),
        Some(pv) if pv.starts_with(b"\x89PNG\r\n\x1a\n") && pv.len() >= 24 => {
            let (w, h) = (be32(pv, 16), be32(pv, 20));
            if !((64..=1024).contains(&w) && (64..=1024).contains(&h)) {
                ck.bad.push(format!(
                    "preview.png is {w} x {h}: 64 to 1024 pixels a side (as the game reads it): resize it, about 512 x 512"
                ));
            }
            if pv.len() > 4 * 1_048_576 {
                ck.bad.push("preview.png is over 4 MB: save it smaller, about 512 x 512".into());
            }
        }
        _ => {}
    }
    let mut sheets: Vec<&String> = files
        .keys()
        .filter(|n| n.starts_with(&format!("{root}machines/")) && n.ends_with(".json"))
        .collect();
    sheets.sort();
    let types: Vec<&str> = man
        .g("types")
        .arr()
        .unwrap_or_default()
        .iter()
        .filter_map(|t| t.s())
        .collect();
    if sheets.is_empty() && types.iter().any(|t| *t == "machine" || *t == "attachment") {
        ck.bad.push("no machines/<id>.json: add the spec sheet, or take \"machine\" and \"attachment\" out of \"types\"".into());
    }
    for sn in sheets {
        if let Err(e) = check_sheet(root, sn, &files, &man, ck) {
            ck.bad.push(e);
        }
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------------------------ drawn tracks

/// A node's triangles as Python's `tri_count` (0 where the Python would stop on a bad file: glb_check has passed).
fn tri_count(g: &J, n: &J) -> i64 {
    let acc = g.g("accessors").arr().unwrap_or_default();
    let Some(mesh) = n
        .g("mesh")
        .pyint()
        .and_then(|k| g.g("meshes").arr().unwrap_or_default().get(k as usize))
    else {
        return 0;
    };
    let mut t = 0;
    for p in mesh.g("primitives").arr().unwrap_or_default() {
        let k = if p.has("indices") {
            p.g("indices")
        } else {
            p.g("attributes").g("POSITION")
        };
        if let Some(a) = k.pyint().and_then(|k| acc.get(k as usize)) {
            t += a.g("count").pyint().unwrap_or(0).div_euclid(3);
        }
    }
    t
}

/// A shoe's triangles: its node's and what hangs under it, other bodies and collision left out.
fn shoe_tris(g: &J, nodes: &[J], bodies: &J, i: usize, depth: usize) -> i64 {
    let n = &nodes[i];
    let mut t = if n.has("mesh") { tri_count(g, n) } else { 0 };
    if depth > MAX_NODES {
        return t;
    }
    for c in n.g("children").arr().unwrap_or_default() {
        let Some(c) = c.pyint().filter(|c| (0..nodes.len() as i64).contains(c)) else {
            continue;
        };
        let nm = nodes[c as usize].g("name");
        if !in_keys(bodies, nm) && !nm.s().is_some_and(|s| s.starts_with("UCX_")) {
            t += shoe_tris(g, nodes, bodies, c as usize, depth + 1);
        }
    }
    t
}

// ------------------------------------------------------------------------------------------------------------ equipment looks

/// The game's own things a pack may give a look ("kind": "equipment"): parts and places, cm, x forward, y right,
/// z up (the table check_pack.py carries, from the game's part sources).
const EQUIPMENT_BASES: &str = include_str!("equipment_bases.json");
const EQ_LODS_OVER: i64 = 5000;
const EQ_MATERIALS: usize = 24;
const EQ_PART_MATERIALS: usize = 16;
const EQ_WORD: usize = 64;

fn eq_world(nodes: &[J], parent: &[i64]) -> Vec<M4> {
    let mut world: Vec<Option<M4>> = vec![None; nodes.len()];
    for i in 0..nodes.len() {
        let mut chain = Vec::new();
        let mut j = i as i64;
        while j != -1 && world[j as usize].is_none() {
            chain.push(j as usize);
            j = parent[j as usize];
        }
        for &k in chain.iter().rev() {
            let n = &nodes[k];
            let mx = n
                .g("matrix")
                .arr()
                .filter(|a| a.len() == 16)
                .and_then(|a| a.iter().map(|v| v.num()).collect::<Option<Vec<f64>>>());
            let m = match mx {
                Some(mx) => {
                    let mut m = [[0.0; 4]; 4];
                    for (r, row) in m.iter_mut().enumerate() {
                        for (c, v) in row.iter_mut().enumerate() {
                            *v = mx[c * 4 + r];
                        }
                    }
                    m
                }
                None => trs(n),
            };
            world[k] = Some(if parent[k] == -1 {
                m
            } else {
                mul(world[parent[k] as usize].as_ref().unwrap_or(&m), &m)
            });
        }
    }
    world
        .into_iter()
        .map(|m| m.unwrap_or([[0.0; 4]; 4]))
        .collect()
}

type V3 = [f64; 3];
/// A part's node: its place and its three axes made square, its scale left out.
type EqFrame = (V3, V3, V3, V3);

fn eq_frame(m: &M4) -> EqFrame {
    let unit = |v: V3| -> Option<V3> {
        let ln = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        (ln > 1e-8).then(|| [v[0] / ln, v[1] / ln, v[2] / ln])
    };
    let cr = |a: V3, b: V3| -> V3 {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let col = |c: usize| [m[0][c], m[1][c], m[2][c]];
    let x = unit(col(0)).unwrap_or([1.0, 0.0, 0.0]);
    let y = unit(col(1)).unwrap_or([0.0, 1.0, 0.0]);
    let z = unit(cr(x, y))
        .or_else(|| unit(cr(x, [0.0, 1.0, 0.0])))
        .or_else(|| unit(cr(x, [0.0, 0.0, 1.0])))
        .unwrap_or([0.0, 0.0, 1.0]);
    (col(3), x, cr(z, x), z)
}

/// A glTF world point in a part's frame, in the game's axes and cm.
fn eq_local(f: &EqFrame, p: V3) -> V3 {
    let d = [p[0] - f.0[0], p[1] - f.0[1], p[2] - f.0[2]];
    let dot = |a: &V3| d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
    let (gx, gy, gz) = (dot(&f.1), dot(&f.2), dot(&f.3));
    [100.0 * gz, -100.0 * gx, 100.0 * gy]
}

/// A JSON value with its keys sorted (for telling materials apart).
fn canon(j: &J) -> String {
    match j {
        J::Obj(o) => {
            let mut kv: Vec<String> = o
                .iter()
                .map(|(k, v)| format!("{}: {}", py_repr_str(k), canon(v)))
                .collect();
            kv.sort();
            format!("{{{}}}", kv.join(", "))
        }
        J::Arr(a) => format!("[{}]", a.iter().map(canon).collect::<Vec<_>>().join(", ")),
        other => py_repr(other),
    }
}

struct EqDrawn {
    lo: V3,
    hi: V3,
    tris: i64,
    mats: HashSet<String>,
}

/// The box, triangles and materials of a node and what hangs under it, up to the next part.
fn eq_drawn(
    g: &J,
    bin: &[u8],
    nodes: &[J],
    world: &[M4],
    start: usize,
    stop: &HashSet<usize>,
    frame: &EqFrame,
) -> Result<EqDrawn, Refuse> {
    let mut d = EqDrawn {
        lo: [f64::INFINITY; 3],
        hi: [f64::NEG_INFINITY; 3],
        tris: 0,
        mats: HashSet::new(),
    };
    let acc = g.g("accessors").arr().unwrap_or_default();
    let views = g.g("bufferViews").arr().unwrap_or_default();
    let mt = g.g("materials").arr();
    let mut stack = vec![start];
    let mut seen = 0usize;
    while let Some(i) = stack.pop() {
        seen += 1;
        if seen > 4 * MAX_NODES {
            break;
        }
        let n = &nodes[i];
        let nm = n.g("name").s().unwrap_or("");
        if n.has("mesh") && !nm.starts_with("UCX_") && !PLACES.iter().any(|p| nm.starts_with(p)) {
            d.tris += tri_count(g, n);
            let m = &world[i];
            let mesh = n
                .g("mesh")
                .pyint()
                .and_then(|k| g.g("meshes").arr().unwrap_or_default().get(k as usize));
            for p in mesh
                .map(|m| m.g("primitives").arr().unwrap_or_default())
                .unwrap_or_default()
            {
                let mat = p
                    .g("material")
                    .pyint()
                    .filter(|k| *k >= 0)
                    .and_then(|k| mt.and_then(|mt| mt.get(k as usize)))
                    .filter(|m| m.is_obj());
                d.mats.insert(match mat {
                    Some(m) => canon(&J::Obj(
                        m.obj()
                            .unwrap_or_default()
                            .iter()
                            .filter(|(q, _)| q == "name" || q == "pbrMetallicRoughness")
                            .cloned()
                            .collect(),
                    )),
                    None => String::new(),
                });
                let Some(a) = p
                    .g("attributes")
                    .g("POSITION")
                    .pyint()
                    .and_then(|k| acc.get(k as usize))
                else {
                    continue;
                };
                let Some(view) = a
                    .g("bufferView")
                    .pyint()
                    .and_then(|k| views.get(k as usize))
                else {
                    continue;
                };
                if a.g("componentType").eqnum() != Some(5126.0) || !a.g("type").eq_str("VEC3") {
                    continue;
                }
                let stride = match view.g("byteStride").pyint() {
                    Some(s) if s != 0 => s,
                    _ => 12,
                };
                let at = view.g("byteOffset").pyint().unwrap_or(0)
                    + a.g("byteOffset").pyint().unwrap_or(0);
                let count = a.g("count").pyint().unwrap_or(0);
                if stride < 12
                    || at < 0
                    || (count > 0 && at + stride * (count - 1) + 12 > bin.len() as i64)
                {
                    return Err("a mesh's points reach past the file's data: export it again as glTF Binary (.glb)".into());
                }
                for q in 0..count.max(0) {
                    let o = (at + stride * q) as usize;
                    let f = |k: usize| {
                        f32::from_le_bytes(bin[o + 4 * k..o + 4 * k + 4].try_into().unwrap()) as f64
                    };
                    let (x, y, z) = (f(0), f(1), f(2));
                    if !(x.is_finite() && y.is_finite() && z.is_finite()) {
                        return Err("a mesh has a point that isn't a number: export it again as glTF Binary (.glb)".into());
                    }
                    let w = eq_local(
                        frame,
                        [
                            m[0][0] * x + m[0][1] * y + m[0][2] * z + m[0][3],
                            m[1][0] * x + m[1][1] * y + m[1][2] * z + m[1][3],
                            m[2][0] * x + m[2][1] * y + m[2][2] * z + m[2][3],
                        ],
                    );
                    for (r, v) in w.iter().enumerate() {
                        d.lo[r] = d.lo[r].min(*v);
                        d.hi[r] = d.hi[r].max(*v);
                    }
                }
            }
        }
        for c in n.g("children").arr().unwrap_or_default() {
            if let Some(c) = c.pyint().filter(|c| (0..nodes.len() as i64).contains(c)) {
                if !stop.contains(&(c as usize)) {
                    stack.push(c as usize);
                }
            }
        }
    }
    Ok(d)
}

/// A look for one of the game's own things, as the game checks it.
fn check_equipment(
    root: &str,
    s: &J,
    mid: &str,
    files: &Files,
    man: &J,
    wh: &str,
    ck: &mut Ck,
) -> Result<(), Refuse> {
    let bases = Parser {
        b: EQUIPMENT_BASES.as_bytes(),
        src: EQUIPMENT_BASES,
    }
    .parse()
    .expect("the equipment table");
    // (one behind a switch of the game's that's off as it ships isn't offered)
    let offered: Vec<&J> = bases
        .arr()
        .unwrap_or_default()
        .iter()
        .filter(|b| !b.g("switch").truthy())
        .collect();
    let Some(base) = offered
        .iter()
        .find(|b| s.g("base").s().is_some() && py_eq(b.g("id"), s.g("base")))
    else {
        ck.bad.push(format!(
            "{wh}: \"base\" must be the game's own thing this look is for: {}",
            offered
                .iter()
                .map(|b| format!("{} ({})", py_str(b.g("id")), py_str(b.g("name"))))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        return Ok(());
    };
    let base_name = py_str(base.g("name"));
    let midj = J::Str(mid.to_string());
    if let Some(why) = check_name(s.g_or("name", &midj), 60) {
        ck.bad.push(format!("{wh}: \"name\" {why}"));
    }
    let pid = man.g("id").s().unwrap_or("");
    let both = pid.chars().count() + mid.chars().count();
    if both + 2 > EQ_WORD {
        ck.bad.push(format!(
            "{wh}: the pack's id and the sheet's id are {both} characters together; for equipment they may be {}: shorten one",
            EQ_WORD - 2
        ));
    }
    for key in [
        "machine",
        "bodies",
        "pins",
        "cylinders",
        "wheels",
        "tracks",
        "tool",
        "fits",
        "hitch",
        "fuel_tank_l",
        "pump_flow",
    ] {
        if s.has(key) {
            ck.warn.push(format!(
                "{wh}: \"{key}\" is ignored: equipment changes the look only, how it works stays the game's"
            ));
        }
    }
    num(s, "price", 0.0, 5e6, wh, &mut ck.bad, false);
    let empty_s = J::Str(String::new());
    let mesh = match s.g_or("mesh", &empty_s).s() {
        Some(m) if name_ok(m).is_none() && m.to_lowercase().ends_with(".glb") => m,
        _ => {
            return Err(format!(
                "{wh}: \"mesh\" must name a .glb inside the pack (meshes/<id>.glb)"
            ))
        }
    };
    let Some(data) = files.get(&format!("{root}{mesh}")) else {
        return Err(format!(
            "{wh}: {mesh} isn't in the pack: add it, or fix the name in \"mesh\""
        ));
    };
    let gw = format!("{wh}: {mesh}");
    let (g, binlen) = glb_parse(data, &gw)?;
    let parent = glb_check(&g, binlen, &gw, &mut ck.bad)?;
    let nodes = g.g("nodes").arr().unwrap_or_default();
    let jl = le32(data, 12) as usize;
    let bin = data
        .get(28 + jl..)
        .map(|b| &b[..binlen.min(b.len())])
        .unwrap_or(&[]);
    let mut names: HashMap<&str, usize> = HashMap::new();
    let mut index: HashMap<&str, usize> = HashMap::new();
    for (i, n) in nodes.iter().enumerate() {
        if let Some(nm) = n.g("name").s() {
            *names.entry(nm).or_insert(0) += 1;
            index.entry(nm).or_insert(i);
        }
    }
    let total: i64 = nodes
        .iter()
        .filter(|n| n.has("mesh"))
        .map(|n| tri_count(&g, n))
        .sum();
    if total > MAX_TRIS {
        ck.bad.push(format!(
            "{wh}: {} triangles in the file (at most {}, the lower levels of detail counted): use fewer",
            commas(total),
            commas(MAX_TRIS)
        ));
    }
    let parts = match s.g("parts").obj() {
        Some(p) if !p.is_empty() => p,
        _ => {
            return Err(format!(
                "{wh}: \"parts\" is missing: {{ \"Body\": {{}}, ... }}, each part you draw by the game's name for it"
            ))
        }
    };
    let node_of = |name: &str, o: &J| -> String {
        match o.g("node").s() {
            Some(n) if o.is_obj() && !n.is_empty() => n.to_string(),
            _ => name.to_string(),
        }
    };
    let lod = |node: &str, k: usize| -> String {
        if k == 0 {
            node.to_string()
        } else {
            format!("{node}_LOD{k}")
        }
    };
    let stop: HashSet<usize> = parts
        .iter()
        .flat_map(|(n, o)| (0..3).map(move |k| (n, o, k)))
        .filter_map(|(n, o, k)| index.get(lod(&node_of(n, o), k).as_str()).copied())
        .collect();
    let world = eq_world(nodes, &parent);
    let base_parts = base.g("parts").arr().unwrap_or_default();
    let known = |name: &str| base_parts.iter().find(|p| p.g("name").eq_str(name));
    let known_names: Vec<String> = base_parts.iter().map(|p| py_str(p.g("name"))).collect();
    let v3 = |j: &J| -> V3 {
        let a = j.arr().unwrap_or_default();
        [0, 1, 2].map(|k| a.get(k).and_then(|v| v.num()).unwrap_or(0.0))
    };
    let metres = |p: V3| {
        format!(
            "{:.2} forward, {:.2} right, {:.2} up",
            p[0] / 100.0,
            p[1] / 100.0,
            p[2] / 100.0
        )
    };
    let max3 = |v: V3| v[0].max(v[1]).max(v[2]);
    let mut used: HashSet<String> = HashSet::new();
    let mut drawn = 0i64;
    let mut mats: HashSet<String> = HashSet::new();
    for (name, o) in parts {
        let pw = format!("{wh} part {name}");
        let Some(ours) = known(name) else {
            ck.bad.push(format!(
                "{pw}: the {base_name} has no part of that name (its parts: {}): use one of those",
                known_names.join(", ")
            ));
            continue;
        };
        if !o.is_obj() {
            ck.bad.push(format!(
                "{pw}: must be {{ }} or {{ \"node\": \"its node's name\" }}"
            ));
            continue;
        }
        if o.has("node") && o.g("node").s().is_none() {
            ck.bad
                .push(format!("{pw}: \"node\" must be a node's name in quotes"));
            continue;
        }
        let node = node_of(name, o);
        let Some(&ni) = index.get(node.as_str()) else {
            ck.bad.push(format!(
                "{pw}: no node \"{node}\" in {mesh}: use the object's name from the .glb (Blender's outliner)"
            ));
            continue;
        };
        if names[node.as_str()] > 1 {
            ck.bad.push(format!(
                "{pw}: {} nodes in {mesh} are named \"{node}\" (one only): rename the others",
                names[node.as_str()]
            ));
            continue;
        }
        if used.contains(&node) {
            ck.bad.push(format!(
                "{pw}: node \"{node}\" is another part's already: give each part its own"
            ));
            continue;
        }
        used.insert(node.clone());
        let frame = eq_frame(&world[ni]);
        let d = eq_drawn(&g, bin, nodes, &world, ni, &stop, &frame)?;
        let (lo, hi, tris) = (d.lo, d.hi, d.tris);
        if tris == 0 || lo[0] > hi[0] {
            ck.bad.push(format!(
                "{pw}: nothing to draw: put a mesh on its node or under it"
            ));
            continue;
        }
        drawn += tris;
        if d.mats.len() > EQ_PART_MATERIALS {
            ck.bad.push(format!(
                "{pw}: {} materials on one part (at most {EQ_PART_MATERIALS}): join some",
                d.mats.len()
            ));
        }
        mats.extend(d.mats);
        let (omin, omax) = (v3(ours.g("min")), v3(ours.g("max")));
        let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
        let osize = [omax[0] - omin[0], omax[1] - omin[1], omax[2] - omin[2]];
        let room = (0.15 * max3(osize)).max(8.0);
        let what = py_str(ours.g("what"));
        if ours.g("hose").truthy() {
            if lo[0].abs() > 2.0 || (hi[0] - 100.0).abs() > 2.0 {
                ck.bad.push(format!(
                    "{pw}: {what} must run from 0 to 1.00 m forward of its node (it's laid end to end); this one runs from {:.2} to {:.2}",
                    lo[0] / 100.0,
                    hi[0] / 100.0
                ));
            }
            if [1, 2]
                .iter()
                .any(|&k| size[k] < 0.5 * osize[k] || size[k] > 1.5 * osize[k])
            {
                ck.bad.push(format!(
                    "{pw}: {:.0} by {:.0} cm across; ours is {:.0} by {:.0}, and it may be half to one and a half times that: make it nearer our size",
                    size[1], size[2], osize[1], osize[2]
                ));
            }
        } else if max3(size) < 0.4 * max3(osize) {
            ck.bad.push(format!(
                "{pw}: it's {:.2} m at its longest and ours is {:.2} m so it may not be in metres: fix the scale (in Blender, Ctrl+A > Scale) and export again",
                max3(size) / 100.0,
                max3(osize) / 100.0
            ));
        } else {
            for (k, (a, b)) in [("back", "forward"), ("left", "right"), ("down", "up")]
                .into_iter()
                .enumerate()
            {
                for (over, way) in [(omin[k] - lo[k], a), (hi[k] - omax[k], b)] {
                    if over > room {
                        ck.bad.push(format!(
                            "{pw}: it stands out {over:.0} cm further {way} than ours (at most {room:.0}): make it smaller there (what you bump into stays the game's)"
                        ));
                    }
                }
            }
        }
        let mut above = tris;
        for k in [1usize, 2] {
            let ln = lod(&node, k);
            let Some(&li) = index.get(ln.as_str()) else {
                if tris > EQ_LODS_OVER {
                    ck.bad.push(format!(
                        "{pw}: {} triangles need two lower levels of detail: add nodes \"{}\" and \"{}\" (parts up to {} don't)",
                        commas(tris),
                        lod(&node, 1),
                        lod(&node, 2),
                        commas(EQ_LODS_OVER)
                    ));
                } else if k == 1 && index.contains_key(lod(&node, 2).as_str()) {
                    ck.bad.push(format!(
                        "{pw}: \"{}\" without \"{ln}\": add it, or rename the one there",
                        lod(&node, 2)
                    ));
                }
                break;
            };
            if names[ln.as_str()] > 1 {
                ck.bad.push(format!(
                    "{pw}: {} nodes in {mesh} are named \"{ln}\" (one only): rename the others",
                    names[ln.as_str()]
                ));
                break;
            }
            let d2 = eq_drawn(&g, bin, nodes, &world, li, &stop, &frame)?;
            if d2.tris == 0 || d2.lo[0] > d2.hi[0] {
                ck.bad.push(format!(
                    "{pw}: \"{ln}\" has nothing to draw: put a mesh on it"
                ));
                break;
            }
            if d2.tris * 10 > above * 7 {
                ck.bad.push(format!(
                    "{pw}: \"{ln}\" has {} triangles; the level before it has {}: use at most 70% of that",
                    commas(d2.tris),
                    commas(above)
                ));
            }
            let off = (0..3)
                .map(|r| (d2.lo[r] - lo[r]).abs().max((d2.hi[r] - hi[r]).abs()))
                .fold(f64::NEG_INFINITY, f64::max);
            if off > room {
                ck.bad.push(format!(
                    "{pw}: \"{ln}\" isn't where \"{node}\" is, or isn't its size ({off:.0} cm off): put it in the same place"
                ));
            }
            mats.extend(d2.mats);
            above = d2.tris;
        }
    }
    let max_tris = base.g("max_triangles").pyint().unwrap_or(0);
    if drawn > max_tris {
        ck.bad.push(format!(
            "{wh}: {} triangles (a look for the {base_name} may have {}, its lower levels not counted): use fewer",
            commas(drawn),
            commas(max_tris)
        ));
    }
    if mats.len() > EQ_MATERIALS {
        ck.bad.push(format!(
            "{wh}: {} materials (at most {EQ_MATERIALS}): join some",
            mats.len()
        ));
    }
    for pt in base.g("points").arr().unwrap_or_default() {
        // (a part it doesn't draw keeps the game's, places and all)
        let part = py_str(pt.g("part"));
        let Some((_, o)) = parts.iter().rev().find(|(n, _)| *n == part) else {
            continue;
        };
        let Some(&ni) = index.get(node_of(&part, o).as_str()) else {
            continue;
        };
        let frame = eq_frame(&world[ni]);
        let pname = py_str(pt.g("name"));
        let what = py_str(pt.g("what"));
        let want = v3(pt.g("at"));
        let Some(&pi) = index.get(pname.as_str()) else {
            ck.bad.push(format!(
                "{wh}: no \"{pname}\" in {mesh} ({what}): add an empty of that name, {} of the {part} part's node (metres)",
                metres(want)
            ));
            continue;
        };
        if names[pname.as_str()] > 1 {
            ck.bad.push(format!(
                "{wh}: {} nodes in {mesh} are named \"{pname}\" (one only): rename the others",
                names[pname.as_str()]
            ));
            continue;
        }
        let m = &world[pi];
        let at = eq_local(&frame, [m[0][3], m[1][3], m[2][3]]);
        let off = dist(at, want);
        let tol = pt.g("tolerance_cm").num().unwrap_or(0.0);
        if off > tol {
            ck.bad.push(format!(
                "{wh}: {pname} ({what}) is at {}, {off:.0} cm off (at most {tol:.0}): move it to {}",
                metres(at),
                metres(want)
            ));
        }
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// The modding kit's example packs (kit 10, game 0.5.14): `VS_MODDING_KIT` names the kit's folder.
    fn kit() -> String {
        let kit = std::env::var("VS_MODDING_KIT").unwrap_or_else(|_| {
            "/tmp/claude-0/-home-user-mcp-cad-vehicle-gen/56019962-3f2c-50fd-bd75-d28f811200d6/scratchpad/round2/vehicle-studio-round-2/modding-kit".into()
        });
        format!("{kit}/examples/packs")
    }
    const FIXTURE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/example_excavator.zip"
    );

    fn excavator() -> Vec<u8> {
        std::fs::read(FIXTURE).expect("the fixture example_excavator.zip")
    }

    /// (pack, warnings, notes, summary) as `python3 -I check_pack.py` prints them; all PASS.
    const EXAMPLES: &[(&str, usize, usize, &str)] = &[
        (
            "example_adt",
            1,
            0,
            "example_adt: 16 bodies, 26,656 triangles, 6 wheels, 46 nodes",
        ),
        (
            "example_crane_truck",
            0,
            0,
            "example_crane_truck: 16 bodies, 18,444 triangles, 4 wheels, 47 nodes",
        ),
        (
            "example_ctl_bucket",
            0,
            0,
            "example_ctl_bucket: 1 bodies, 5,140 triangles, 0 wheels, 10 nodes",
        ),
        (
            "example_ctl_digger",
            0,
            0,
            "example_ctl_digger: 11 bodies, 108,288 triangles, 0 wheels, 41 nodes",
        ),
        (
            "example_dump_trailer",
            0,
            1,
            "example_dump_trailer: 11 bodies, 24,636 triangles, 6 wheels, 30 nodes",
        ),
        (
            "example_equipment_trailer",
            0,
            1,
            "example_equipment_trailer: 8 bodies, 16,608 triangles, 4 wheels, 27 nodes",
        ),
        (
            "example_excavator",
            0,
            0,
            "example_excavator: 21 bodies, 1,508 triangles, 0 wheels, 52 nodes",
        ),
        (
            "example_flatbed_semi",
            0,
            2,
            "example_flatbed_semi: 6 bodies, 33,524 triangles, 4 wheels, 23 nodes",
        ),
        (
            "example_fuel_trailer",
            0,
            1,
            "example_fuel_trailer: 3 bodies, 8,084 triangles, 2 wheels, 12 nodes",
        ),
        (
            "example_light_tower",
            0,
            1,
            "example_light_tower: 6 bodies, 8,176 triangles, 2 wheels, 23 nodes",
        ),
        (
            "example_lowboy_semi",
            0,
            2,
            "example_lowboy_semi: 8 bodies, 33,728 triangles, 4 wheels, 31 nodes",
        ),
        (
            "example_pickup",
            0,
            0,
            "example_pickup: 5 bodies, 225,490 triangles, 4 wheels, 29 nodes",
        ),
        (
            "example_semi_tractor",
            0,
            1,
            "example_semi_tractor: 8 bodies, 43,116 triangles, 6 wheels, 24 nodes",
        ),
        (
            "example_textured_pickup",
            0,
            0,
            "example_textured_pickup: 5 bodies, 225,490 triangles, 4 wheels, 29 nodes",
        ),
        (
            "example_tipper_semi",
            0,
            2,
            "example_tipper_semi: 10 bodies, 33,724 triangles, 4 wheels, 26 nodes",
        ),
        (
            "example_water_trailer",
            0,
            1,
            "example_water_trailer: 3 bodies, 8,120 triangles, 2 wheels, 13 nodes",
        ),
        // (an equipment look: the Python prints no summary for one)
        ("example_open_pump", 0, 0, ""),
    ];

    #[test]
    fn check_examples_pass_as_in_python() {
        let mut ran = 0;
        for (name, warns, notes, summary) in EXAMPLES {
            let path = format!("{}/{name}.zip", kit());
            let Ok(bytes) = std::fs::read(&path) else {
                println!("note: {path} isn't here (no modding kit); skipped");
                continue;
            };
            let r = check_zip(&bytes);
            assert!(r.pass(), "{name}: {:?}", r.errors);
            assert_eq!(r.summary, *summary, "{name}");
            assert_eq!(r.warnings.len(), *warns, "{name}: {:?}", r.warnings);
            assert_eq!(r.notes.len(), *notes, "{name}: {:?}", r.notes);
            ran += 1;
        }
        println!("{ran} example packs checked");
    }

    #[test]
    fn check_example_adt_warning_wording() {
        let Ok(bytes) = std::fs::read(format!("{}/example_adt.zip", kit())) else {
            println!("note: the modding kit isn't here; skipped");
            return;
        };
        assert_eq!(
            check_zip(&bytes).warnings,
            ["machines/example_adt.json cylinder Hoist: a 2.24 m stroke out of a 1.11 m closed length is longer than real cylinders go"]
        );
    }

    #[test]
    fn check_fixture_passes() {
        let r = check_zip(&excavator());
        assert_eq!(
            r,
            Report {
                summary: "example_excavator: 21 bodies, 1,508 triangles, 0 wheels, 52 nodes".into(),
                ..Report::default()
            }
        );
    }

    /// The fixture with its sheet changed (`edit`) and, if `VS_PACK_DUMP` names a folder, written there to run the
    /// Python on.
    fn edited(tag: &str, edit: impl Fn(&mut serde_json::Value)) -> Vec<u8> {
        let src = excavator();
        let mut z = zip::ZipArchive::new(Cursor::new(&src[..])).unwrap();
        let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for i in 0..z.len() {
            let mut f = z.by_index(i).unwrap();
            let name = f.name().to_string();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            if name.ends_with("machines/example_excavator.json") {
                let mut v: serde_json::Value = serde_json::from_slice(&data).unwrap();
                edit(&mut v);
                data = serde_json::to_vec_pretty(&v).unwrap();
            }
            out.start_file(name, opts).unwrap();
            out.write_all(&data).unwrap();
        }
        let bytes = out.finish().unwrap().into_inner();
        if let Ok(dir) = std::env::var("VS_PACK_DUMP") {
            std::fs::write(format!("{dir}/{tag}.zip"), &bytes).unwrap();
        }
        bytes
    }

    #[test]
    fn check_too_many_bodies() {
        let bytes = edited("bodies25", |v| {
            let b = v["bodies"].as_object_mut().unwrap();
            for i in 0..4 {
                b.insert(
                    format!("Extra{i}"),
                    serde_json::json!({ "parent": "Chassis", "mass_kg": 10 }),
                );
            }
        });
        let r = check_zip(&bytes);
        let mut want = vec!["machines/example_excavator.json: 25 bodies (at most 24): join parts that move together into one body".to_string()];
        for i in 0..4 {
            want.push(format!(
                "machines/example_excavator.json body Extra{i}: no node of that name in meshes/example_excavator.glb: use the object's name from the .glb (Blender's outliner)"
            ));
        }
        assert_eq!(r.errors, want);
    }

    #[test]
    fn check_missing_pin_node() {
        let bytes = edited("nopin", |v| {
            let pins = v["pins"].as_object_mut().unwrap();
            let p = pins.remove("PIN_Boom").unwrap();
            pins.insert("PIN_Nope".into(), p);
        });
        assert_eq!(
            check_zip(&bytes).errors,
            ["machines/example_excavator.json pin PIN_Nope: no node of that name in meshes/example_excavator.glb (put an empty at the pin)"]
        );
    }

    #[test]
    fn check_bad_id() {
        let bytes = edited("badid", |v| v["id"] = "Bad Id!".into());
        assert_eq!(
            check_zip(&bytes).errors,
            ["machines/example_excavator.json: \"id\" must be 4 to 40 of a-z 0-9 _ -"]
        );
        let bytes = edited("otherid", |v| v["id"] = "other_digger".into());
        assert_eq!(
            check_zip(&bytes).errors,
            ["machines/example_excavator.json: the file must be named after its id: rename it other_digger.json, or change its \"id\""]
        );
    }

    #[test]
    fn check_bad_zip_and_json() {
        assert_eq!(
            check_zip(b"").errors,
            ["the file is empty (0 bytes): zip the pack's folder again"]
        );
        assert_eq!(
            check_zip(b"not a zip").errors,
            ["it isn't a readable .zip (cut short, or not a zip at all): zip the pack's folder again (.zip, not .rar or .7z)"]
        );
        let p = |s: &str| {
            Parser {
                b: s.as_bytes(),
                src: s,
            }
            .parse()
        };
        assert_eq!(
            p("{\"a\": 1, \"a\": 2}").unwrap_err(),
            "the key \"a\" is in it twice"
        );
        assert_eq!(p("[1, NaN]").unwrap_err(), "NaN isn't a JSON number");
        assert_eq!(p("[1e999]").unwrap_err(), "the number 1e999 is too big");
        assert_eq!(
            p("{\"a\": 1,\n \"b\" 2}").unwrap_err(),
            "Expecting ':' delimiter: line 2 column 6 (char 14)"
        );
        assert_eq!(
            p("[1, 2,]").unwrap_err(),
            "Illegal trailing comma before end of array: line 1 column 6 (char 5)"
        );
        assert!(matches!(
            p("{\"a\": [1, 2.5, true, null, \"x\\u00e9\"]}").unwrap(),
            J::Obj(_)
        ));
    }

    #[test]
    fn check_number_words() {
        assert_eq!(nice(5e6), "5,000,000");
        assert_eq!(nice(1e-5), "1e-05");
        assert_eq!(nice(0.05), "0.05");
        assert_eq!(fmt_g(-117.0), "-117");
        assert_eq!(fmt_g(1234567.0), "1.23457e+06");
        assert_eq!(py_float_repr(3.55), "3.55");
        assert_eq!(py_float_repr(25.0), "25.0");
        assert_eq!(py_float_repr(1e-5), "1e-05");
    }

    #[test]
    fn check_texture_rules() {
        // a 4 x 4 RGBA PNG header, and a 3 x 8 one
        let png = |w: u32, h: u32, depth: u8, ct: u8| {
            let mut d = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
            d.extend(w.to_be_bytes());
            d.extend(h.to_be_bytes());
            d.extend([depth, ct, 0, 0, 0, 0, 0, 0, 0]);
            d
        };
        assert_eq!(picture_info(&png(4, 4, 8, 6)), Ok((4, 4)));
        assert!(picture_info(&png(4, 4, 8, 4)).is_err());
        let jpeg = [
            0xff, 0xd8, 0xff, 0xc2, 0, 11, 8, 0, 64, 0, 128, 3, 0, 0, 0, 0, 0xff, 0xd9,
        ];
        assert_eq!(picture_info(&jpeg), Ok((128, 64)));
        let mut files = Files::new();
        files.insert("p/textures/a.png".into(), png(4, 4, 8, 6));
        files.insert("p/textures/b.png".into(), png(3, 8, 8, 2));
        let s: J = Parser {
            b: br#"{"textures": {"base": {"color": "textures/a.png", "normal": "textures/b.png", "roughness": 2},
                "liveries": [{"id": "Bad", "name": "x", "color": "textures/missing.png"}], "materials": [1]}}"#,
            src: "",
        }
        .parse_bytes();
        let mut warn = Vec::new();
        check_textures(&s, "machines/x.json", "p/", &files, &mut warn);
        assert_eq!(
            warn,
            [
                "machines/x.json textures: \"materials\" is a list of glTF material names (or a word in them), like [\"Body\", \"Cab\"]",
                "machines/x.json textures.liveries[0]: \"id\" is 1 to 20 of a-z 0-9 _ -; it's left out",
                "machines/x.json textures.base: \"roughness\" is 2; it must be from 0 to 1",
                "machines/x.json textures.base.normal \"textures/b.png\" is 3 x 8: each side a power of two from 4 to 4096 (256, 512, 1024, 2048, 4096): resize it; it's left out",
                "machines/x.json textures.liveries[0].color \"textures/missing.png\" isn't in the pack: add it, or fix the name; it's left out",
            ]
        );
    }

    impl Parser<'_> {
        fn parse_bytes(&self) -> J {
            let src = std::str::from_utf8(self.b).unwrap();
            Parser { b: self.b, src }.parse().unwrap()
        }
    }
}
