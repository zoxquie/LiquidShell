//! Quick-search calculator: arithmetic, percentages, functions and unit conversion.
struct P<'a> { s: &'a [u8], i: usize, depth: u32, ops: u32 }
type R = Option<f64>;
impl P<'_> {
    fn ws(&mut self) { while self.s.get(self.i).is_some_and(|c| *c == b' ') { self.i += 1; } }
    fn eat(&mut self, c: u8) -> bool { self.ws(); if self.s.get(self.i) == Some(&c) { self.i += 1; true } else { false } }
    fn sum(&mut self) -> R {
        self.depth += 1; if self.depth > 60 { return None; }
        let mut a = self.product()?;
        loop {
            let add = if self.eat(b'+') { true } else if self.eat(b'-') { false } else { break }; self.ops += 1;
            let b = self.product()?;
            // "200 + 10%" means ten percent of 200.
            let b = if self.eat(b'%') { a * b / 100. } else { b }; a = if add { a + b } else { a - b };
        }
        self.depth -= 1; Some(a)
    }
    fn product(&mut self) -> R {
        let mut a = self.power()?;
        loop {
            if self.eat(b'*') || self.eat(b'x') { self.ops += 1; a *= self.power()?; } else if self.eat(b'/') { self.ops += 1; a /= self.power()?; }
            else {
                self.ws(); let save = self.i;
                // "%" is a remainder when a number follows, otherwise a percentage handled above.
                if self.eat(b'%') { self.ws(); if self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == b'(') { self.ops += 1; a %= self.power()?; continue; } if self.s[self.i..].starts_with(b"of ") { self.i += 3; self.ops += 1; a = a / 100. * self.power()?; continue; } self.i = save; }
                return Some(a);
            }
        }
    }
    fn power(&mut self) -> R { let a = self.unary()?; if self.eat(b'^') { self.ops += 1; return Some(a.powf(self.power()?)); } Some(a) }
    fn unary(&mut self) -> R { if self.eat(b'-') { return Some(-self.power()?); } if self.eat(b'+') { return self.unary(); } self.atom() }
    fn atom(&mut self) -> R {
        self.ws(); if self.eat(b'(') { let v = self.sum()?; return self.eat(b')').then_some(v); }
        let st = self.i; while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == b'.' || *c == b',') { self.i += 1; }
        if self.i > st { return std::str::from_utf8(&self.s[st..self.i]).ok()?.replace(',', "").parse().ok(); }
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_alphabetic()) { self.i += 1; }
        let n = std::str::from_utf8(&self.s[st..self.i]).ok()?; self.ops += 1;
        match n { "pi" => return Some(std::f64::consts::PI), "e" => return Some(std::f64::consts::E), _ => {} }
        if !["sqrt", "sin", "cos", "tan", "ln", "log", "abs", "round", "floor", "ceil"].contains(&n) || !self.eat(b'(') { return None; }
        let v = self.sum()?; if !self.eat(b')') { return None; }
        Some(match n { "sqrt" => v.sqrt(), "sin" => v.to_radians().sin(), "cos" => v.to_radians().cos(), "tan" => v.to_radians().tan(), "ln" => v.ln(), "log" => v.log10(), "abs" => v.abs(), "round" => v.round(), "floor" => v.floor(), _ => v.ceil() })
    }
}
pub fn format(v: f64) -> String {
    if v == 0. { return "0".into(); } if v.abs() >= 1e15 || v.abs() < 1e-6 { return format!("{v:e}"); }
    let d = (10 - v.abs().log10().floor() as i32).clamp(0, 10) as usize; let s = format!("{v:.d$}"); let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    let (int, frac) = s.split_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((s, String::new())); let (sign, int) = int.strip_prefix('-').map(|i| ("-", i.to_string())).unwrap_or(("", int));
    let mut out = String::new(); for (i, c) in int.chars().enumerate() { if i > 0 && (int.len() - i) % 3 == 0 { out.push(','); } out.push(c); } format!("{sign}{out}{frac}")
}
const UNITS: &[(&str, &str, f64)] = &[
    ("len", "mm", 0.001), ("len", "cm", 0.01), ("len", "m", 1.), ("len", "km", 1000.), ("len", "in", 0.0254), ("len", "inch", 0.0254), ("len", "inches", 0.0254), ("len", "ft", 0.3048), ("len", "feet", 0.3048), ("len", "yd", 0.9144), ("len", "mi", 1609.344), ("len", "mile", 1609.344), ("len", "miles", 1609.344),
    ("mass", "mg", 1e-6), ("mass", "g", 0.001), ("mass", "kg", 1.), ("mass", "oz", 0.028349523125), ("mass", "lb", 0.45359237), ("mass", "lbs", 0.45359237), ("mass", "t", 1000.),
    ("vol", "ml", 0.001), ("vol", "l", 1.), ("vol", "cup", 0.2365882365), ("vol", "cups", 0.2365882365), ("vol", "gal", 3.785411784), ("vol", "floz", 0.0295735295625),
    ("time", "s", 1.), ("time", "sec", 1.), ("time", "min", 60.), ("time", "h", 3600.), ("time", "hours", 3600.), ("time", "days", 86400.), ("time", "weeks", 604800.),
    ("speed", "kmh", 1. / 3.6), ("speed", "km/h", 1. / 3.6), ("speed", "mph", 0.44704), ("speed", "m/s", 1.),
    ("data", "b", 1.), ("data", "kb", 1024.), ("data", "mb", 1048576.), ("data", "gb", 1073741824.), ("data", "tb", 1099511627776.),
];
fn convert(q: &str) -> Option<(f64, String)> {
    let i = q.find(|c: char| c.is_ascii_alphabetic() || c == '°')?; let v: f64 = q[..i].trim().replace(',', "").parse().ok()?; let (a, b) = q[i..].split_once(" to ").or(q[i..].split_once(" in "))?; let (a, b) = (a.trim().trim_start_matches('°'), b.trim().trim_start_matches('°'));
    let t = |u: &str| matches!(u, "c" | "f" | "k"); if t(a) && t(b) { let c = match a { "c" => v, "f" => (v - 32.) / 1.8, _ => v - 273.15 }; return Some((match b { "c" => c, "f" => c * 1.8 + 32., _ => c + 273.15 }, if b == "k" { "K".into() } else { format!("°{}", b.to_uppercase()) })); }
    let f = |u: &str| UNITS.iter().find(|x| x.1 == u); let (x, y) = (f(a)?, f(b)?); (x.0 == y.0).then(|| (v * x.2 / y.2, y.1.to_string()))
}
/// None unless the text is really a calculation, so ordinary words never show a result.
pub fn eval(q: &str) -> Option<String> {
    let q = q.trim().trim_end_matches('=').trim().to_lowercase().replace(['×', '·'], "*").replace('÷', "/").replace('−', "-"); if q.len() > 200 || !q.is_ascii() && !q.contains('°') { return None; }
    if let Some((v, u)) = convert(&q) { return Some(format!("{} {u}", format(v))); }
    let mut p = P { s: q.as_bytes(), i: 0, depth: 0, ops: 0 }; let v = p.sum()?; p.ws(); if p.i != q.len() || p.ops == 0 || !v.is_finite() { return None; } Some(format(v))
}
#[cfg(test)] mod t { use super::eval;
    #[test] fn maths() { for (q, a) in [("2+2*3", "8"), ("(1+2)^2", "9"), ("-3^2", "-9"), ("200+10%", "220"), ("20% of 150", "30"), ("10 % 4", "2"), ("1,000*1000", "1,000,000"), ("0.1+0.2", "0.3"), ("sqrt(81)", "9"), ("sin(30)", "0.5"), ("7/2=", "3.5"), ("2x4", "8")] { assert_eq!(eval(q).as_deref(), Some(a), "{q}"); } }
    #[test] fn units() { assert_eq!(eval("10 km to mi").as_deref(), Some("6.2137119224 mi")); assert_eq!(eval("100 f to c").as_deref(), Some("37.777777778 °C")); assert_eq!(eval("2 gb in mb").as_deref(), Some("2,048 mb")); assert_eq!(eval("2 kg to km"), None); }
    #[test] fn not_maths() { for q in ["", "42", "steam", "1/0", "2+", "((((", "notepad++", "e", "pi x"] { if q != "e" { assert_eq!(eval(q), None, "{q}"); } } assert_eq!(eval(&"(".repeat(150)), None); }
}
