use crate::error::Error;
use serde_json::{Map, Number, Value};

const SURROGATE_BASE: u32 = 0x10F800;
const MAX_SAFE: u64 = 9_007_199_254_740_992;
const MAX_DEPTH: usize = 512;

pub fn lone_surrogate(unit: u16) -> char {
    char::from_u32(SURROGATE_BASE + (unit as u32 - 0xD800)).unwrap_or('\u{FFFD}')
}

fn surrogate_unit(c: char) -> Option<u16> {
    let n = c as u32;
    (SURROGATE_BASE..SURROGATE_BASE + 0x800)
        .contains(&n)
        .then(|| (n - SURROGATE_BASE + 0xD800) as u16)
}

pub fn units_to_string(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied())
        .map(|r| r.unwrap_or_else(|e| lone_surrogate(e.unpaired_surrogate())))
        .collect()
}

pub fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

pub fn slice(s: &str, start: usize, end: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    let end = end.min(units.len());
    let start = start.min(end);
    units_to_string(&units[start..end])
}

pub fn trim(s: &str) -> &str {
    let is_space = |c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{FEFF}';
    s.trim_matches(is_space)
}

pub fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

pub fn call_error(v: Option<&Value>, expr: &str, method: &str) -> Error {
    if matches!(v, Some(Value::Null)) {
        return Error::type_error(format!(
            "Cannot read properties of null (reading '{method}')"
        ));
    }
    Error::type_error(format!("{expr}.{method} is not a function"))
}

pub fn read_error(property: &str) -> Error {
    Error::type_error(format!(
        "Cannot read properties of null (reading '{property}')"
    ))
}

pub fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object().and_then(|o| o.get(key))
}

pub fn chain<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a Value> {
    let mut cur = v;
    for (i, key) in keys.iter().enumerate() {
        cur = get(cur, key)?;
        if cur.is_null() && i + 1 < keys.len() {
            return None;
        }
    }
    Some(cur)
}

pub fn put(out: &mut Map<String, Value>, key: &str, v: Option<&Value>) {
    if let Some(v) = v {
        out.insert(key.to_string(), v.clone());
    }
}

pub fn or_null(v: Option<&Value>) -> Value {
    v.cloned().unwrap_or(Value::Null)
}

pub fn nullish(v: Option<&Value>) -> bool {
    matches!(v, None | Some(Value::Null))
}

pub fn length(v: Option<&Value>) -> Option<usize> {
    match v {
        Some(Value::Array(a)) => Some(a.len()),
        Some(Value::String(s)) => Some(utf16_len(s)),
        _ => None,
    }
}

pub fn has_length(v: Option<&Value>) -> bool {
    length(v).is_some_and(|n| n > 0)
}

pub fn to_js_string(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => number_to_string(n),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|i| match i {
                Value::Null => String::new(),
                other => to_js_string(Some(other)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

pub fn format_f64(f: f64) -> String {
    if f.is_nan() {
        return "NaN".into();
    }
    if f.is_infinite() {
        return if f > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if f == 0.0 {
        return "0".into();
    }
    let sign = if f < 0.0 { "-" } else { "" };
    let exp_form = format!("{:e}", f.abs());
    let (mantissa, exponent) = exp_form.split_once('e').unwrap_or((&exp_form, "0"));
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let n = exponent.parse::<i32>().unwrap_or(0) + 1;
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let e = n - 1;
        let sign_e = if e < 0 { '-' } else { '+' };
        if k == 1 {
            format!("{digits}e{sign_e}{}", e.abs())
        } else {
            format!("{}.{}e{sign_e}{}", &digits[..1], &digits[1..], e.abs())
        }
    };
    format!("{sign}{body}")
}

pub fn number_to_string(n: &Number) -> String {
    if let Some(i) = n.as_i64() {
        if i.unsigned_abs() <= MAX_SAFE {
            return i.to_string();
        }
    } else if let Some(u) = n.as_u64() {
        if u <= MAX_SAFE {
            return u.to_string();
        }
    }
    format_f64(n.as_f64().unwrap_or(0.0))
}

fn index_key(key: &str) -> Option<u64> {
    let b = key.as_bytes();
    if b.is_empty() || b.len() > 10 || !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    if b.len() > 1 && b[0] == b'0' {
        return None;
    }
    key.parse::<u64>().ok().filter(|n| *n < 4_294_967_295)
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => match surrogate_unit(c) {
                Some(unit) => out.push_str(&format!("\\u{unit:04x}")),
                None => out.push(c),
            },
        }
    }
    out.push('"');
}

fn write_value(v: &Value, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => {
            let f = n.as_f64().unwrap_or(0.0);
            if n.is_f64() && !f.is_finite() {
                out.push_str("null");
            } else {
                out.push_str(&number_to_string(n));
            }
        }
        Value::String(s) => write_string(s, out),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            if entries.iter().any(|(k, _)| index_key(k).is_some()) {
                let (mut indexed, rest): (Vec<_>, Vec<_>) = entries
                    .into_iter()
                    .partition(|(k, _)| index_key(k).is_some());
                indexed.sort_by_key(|(k, _)| index_key(k));
                indexed.extend(rest);
                entries = indexed;
            }
            for (i, (k, v)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(k, out);
                out.push(':');
                write_value(v, out);
            }
            out.push('}');
        }
    }
}

pub fn stringify(v: &Value) -> String {
    let mut out = String::new();
    write_value(v, &mut out);
    out
}

pub fn normalize(value: &Value) -> Value {
    match value {
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < MAX_SAFE as f64 => {
                Value::from(f as i64)
            }
            Some(f) if (n.is_i64() || n.is_u64()) && f.abs() >= MAX_SAFE as f64 => {
                Number::from_f64(f).map_or(Value::Null, Value::Number)
            }
            _ => value.clone(),
        },
        Value::Array(items) => Value::Array(items.iter().map(normalize).collect()),
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), normalize(v))).collect())
        }
        _ => value.clone(),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tok {
    Eos,
    Number,
    Str,
    Lbrace,
    Rbrace,
    Lbrack,
    Rbrack,
    Colon,
    Comma,
    True,
    False,
    Null,
    Ws,
    Illegal,
}

fn token(c: Option<u16>) -> Tok {
    match c {
        None => Tok::Eos,
        Some(c) => match c {
            0x22 => Tok::Str,
            0x2D | 0x30..=0x39 => Tok::Number,
            0x7B => Tok::Lbrace,
            0x7D => Tok::Rbrace,
            0x5B => Tok::Lbrack,
            0x5D => Tok::Rbrack,
            0x3A => Tok::Colon,
            0x2C => Tok::Comma,
            0x74 => Tok::True,
            0x66 => Tok::False,
            0x6E => Tok::Null,
            0x20 | 0x09 | 0x0A | 0x0D => Tok::Ws,
            _ => Tok::Illegal,
        },
    }
}

const MAX_CONTEXT: usize = 10;
const MIN_SOURCE_FOR_CONTEXT: usize = MAX_CONTEXT * 2 + 1;

struct Parser<'a> {
    s: &'a [u16],
    i: usize,
    depth: usize,
}

impl Parser<'_> {
    fn cur(&self) -> Option<u16> {
        self.s.get(self.i).copied()
    }

    fn skip_ws(&mut self) {
        while token(self.cur()) == Tok::Ws {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Tok {
        self.skip_ws();
        token(self.cur())
    }

    fn location(&self) -> (usize, usize) {
        let mut line = 1;
        let mut last_break = 0;
        let mut c = 0;
        while c < self.i {
            if self.s[c] == 0x0D && c + 1 < self.i && self.s[c + 1] == 0x0A {
                c += 1;
            }
            if self.s[c] == 0x0D || self.s[c] == 0x0A {
                line += 1;
                last_break = c + 1;
            }
            c += 1;
        }
        (line, 1 + (c - last_break))
    }

    fn fail(&self, explicit: Option<&str>) -> String {
        if let Some(text) = explicit {
            let (line, column) = self.location();
            let joiner = if text.ends_with("after JSON") {
                ""
            } else {
                " in JSON"
            };
            return format!(
                "{text}{joiner} at position {} (line {line} column {column})",
                self.i
            );
        }
        let tok = token(self.cur());
        let (line, column) = self.location();
        let at = format!("at position {} (line {line} column {column})", self.i);
        match tok {
            Tok::Eos => "Unexpected end of JSON input".into(),
            Tok::Number => format!("Unexpected number in JSON {at}"),
            Tok::Str => format!("Unexpected string in JSON {at}"),
            _ => {
                let source = units_to_string(self.s);
                if matches!(
                    source.as_str(),
                    "[object Object]" | "NaN" | "Infinity" | "undefined"
                ) {
                    return format!("\"{source}\" is not valid JSON");
                }
                let ch = units_to_string(&self.s[self.i..self.i + 1]);
                let len = self.s.len();
                if len >= MIN_SOURCE_FOR_CONTEXT {
                    let pos = self.i;
                    if pos < MAX_CONTEXT {
                        let ctx = units_to_string(&self.s[..pos + MAX_CONTEXT]);
                        format!("Unexpected token '{ch}', \"{ctx}\"... is not valid JSON")
                    } else if pos < len - MAX_CONTEXT {
                        let ctx = units_to_string(&self.s[pos - MAX_CONTEXT..pos + MAX_CONTEXT]);
                        format!("Unexpected token '{ch}', ...\"{ctx}\"... is not valid JSON")
                    } else {
                        let ctx = units_to_string(&self.s[pos - MAX_CONTEXT..]);
                        format!("Unexpected token '{ch}', ...\"{ctx}\" is not valid JSON")
                    }
                } else {
                    format!("Unexpected token '{ch}', \"{source}\" is not valid JSON")
                }
            }
        }
    }

    fn value(&mut self) -> Result<Value, String> {
        let tok = self.peek();
        match tok {
            Tok::Str => self.string().map(Value::String),
            Tok::Number => self.number(),
            Tok::Lbrace => self.object(),
            Tok::Lbrack => self.array(),
            Tok::True => self.literal("true", Value::Bool(true)),
            Tok::False => self.literal("false", Value::Bool(false)),
            Tok::Null => self.literal("null", Value::Null),
            _ => Err(self.fail(None)),
        }
    }

    fn literal(&mut self, word: &str, value: Value) -> Result<Value, String> {
        for expected in word.bytes() {
            if self.cur() != Some(expected as u16) {
                return Err(self.fail(None));
            }
            self.i += 1;
        }
        Ok(value)
    }

    fn digit(&self) -> bool {
        matches!(self.cur(), Some(0x30..=0x39))
    }

    fn number(&mut self) -> Result<Value, String> {
        let start = self.i;
        if self.cur() == Some(0x2D) {
            self.i += 1;
            if !self.digit() {
                return Err(self.fail(Some("No number after minus sign")));
            }
        }
        if self.cur() == Some(0x30) {
            self.i += 1;
            if self.digit() {
                return Err(self.fail(None));
            }
        } else {
            while self.digit() {
                self.i += 1;
            }
        }
        let mut integral = true;
        if self.cur() == Some(0x2E) {
            integral = false;
            self.i += 1;
            if !self.digit() {
                return Err(self.fail(Some("Unterminated fractional number")));
            }
            while self.digit() {
                self.i += 1;
            }
        }
        if matches!(self.cur(), Some(0x65 | 0x45)) {
            integral = false;
            self.i += 1;
            if matches!(self.cur(), Some(0x2B | 0x2D)) {
                self.i += 1;
            }
            if !self.digit() {
                return Err(self.fail(Some("Exponent part is missing a number")));
            }
            while self.digit() {
                self.i += 1;
            }
        }
        let text = units_to_string(&self.s[start..self.i]);
        let _ = integral;
        let f: f64 = text.parse().unwrap_or(0.0);
        if !f.is_finite() {
            return Ok(Value::Null);
        }
        if f.fract() == 0.0 && f.abs() < MAX_SAFE as f64 {
            return Ok(Value::from(f as i64));
        }
        Ok(Number::from_f64(f).map_or(Value::Null, Value::Number))
    }

    fn string(&mut self) -> Result<String, String> {
        self.i += 1;
        let mut units: Vec<u16> = Vec::new();
        loop {
            let Some(c) = self.cur() else {
                return Err(self.fail(Some("Unterminated string")));
            };
            match c {
                0x22 => {
                    self.i += 1;
                    return Ok(units_to_string(&units));
                }
                0x5C => {
                    self.i += 1;
                    let Some(e) = self.cur() else {
                        return Err(self.fail(None));
                    };
                    match e {
                        0x22 | 0x5C | 0x2F => units.push(e),
                        0x62 => units.push(8),
                        0x66 => units.push(12),
                        0x6E => units.push(10),
                        0x72 => units.push(13),
                        0x74 => units.push(9),
                        0x75 => {
                            let mut code = 0u16;
                            for _ in 0..4 {
                                self.i += 1;
                                let digit = self
                                    .cur()
                                    .and_then(|d| char::from_u32(d as u32))
                                    .and_then(|d| d.to_digit(16));
                                match digit {
                                    Some(d) => code = code * 16 + d as u16,
                                    None => return Err(self.fail(Some("Bad Unicode escape"))),
                                }
                            }
                            units.push(code);
                        }
                        _ => return Err(self.fail(Some("Bad escaped character"))),
                    }
                    self.i += 1;
                }
                c if c < 0x20 => {
                    return Err(self.fail(Some("Bad control character in string literal")))
                }
                c => {
                    units.push(c);
                    self.i += 1;
                }
            }
        }
    }

    fn enter(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("Maximum call stack size exceeded".into());
        }
        Ok(())
    }

    fn array(&mut self) -> Result<Value, String> {
        self.enter()?;
        self.i += 1;
        let mut items = Vec::new();
        if self.peek() == Tok::Rbrack {
            self.i += 1;
            self.depth -= 1;
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.value()?);
            match self.peek() {
                Tok::Comma => self.i += 1,
                Tok::Rbrack => {
                    self.i += 1;
                    break;
                }
                _ => return Err(self.fail(Some("Expected ',' or ']' after array element"))),
            }
        }
        self.depth -= 1;
        Ok(Value::Array(items))
    }

    fn object(&mut self) -> Result<Value, String> {
        self.enter()?;
        self.i += 1;
        let mut map = Map::new();
        if self.peek() == Tok::Rbrace {
            self.i += 1;
            self.depth -= 1;
            return Ok(Value::Object(map));
        }
        let mut first = true;
        loop {
            if self.peek() != Tok::Str {
                return Err(self.fail(Some(if first {
                    "Expected property name or '}'"
                } else {
                    "Expected double-quoted property name"
                })));
            }
            first = false;
            let key = self.string()?;
            if self.peek() != Tok::Colon {
                return Err(self.fail(Some("Expected ':' after property name")));
            }
            self.i += 1;
            let value = self.value()?;
            map.insert(key, value);
            match self.peek() {
                Tok::Comma => self.i += 1,
                Tok::Rbrace => {
                    self.i += 1;
                    break;
                }
                _ => return Err(self.fail(Some("Expected ',' or '}' after property value"))),
            }
        }
        self.depth -= 1;
        Ok(Value::Object(map))
    }
}

pub fn parse(text: &str) -> Result<Value, String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut p = Parser {
        s: &units,
        i: 0,
        depth: 0,
    };
    let value = p.value()?;
    if p.peek() != Tok::Eos {
        return Err(p.fail(Some("Unexpected non-whitespace character after JSON")));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn formats_numbers_like_javascript() {
        let cases: [(f64, &str); 12] = [
            (1.0, "1"),
            (-0.0, "0"),
            (0.5, "0.5"),
            (123456789012345680000.0, "123456789012345680000"),
            (1e21, "1e+21"),
            (1.5e300, "1.5e+300"),
            (1e-7, "1e-7"),
            (0.000001, "0.000001"),
            (1.2345e-7, "1.2345e-7"),
            (-2.5, "-2.5"),
            (100.0, "100"),
            (4.35, "4.35"),
        ];
        for (f, expected) in cases {
            assert_eq!(format_f64(f), expected, "{f}");
        }
    }

    #[test]
    fn stringifies_like_json_stringify() {
        let v = json!({"b": 1, "10": 2, "2": 3, "a": [1.5, null, "x\u{1}\n\"\\"]});
        assert_eq!(
            stringify(&v),
            r#"{"2":3,"10":2,"b":1,"a":[1.5,null,"x\u0001\n\"\\"]}"#
        );
        assert_eq!(stringify(&json!(1.0e22)), "1e+22");
        assert_eq!(
            stringify(&Value::String(lone_surrogate(0xD83D).to_string())),
            r#""\ud83d""#
        );
    }

    #[test]
    fn parses_numbers_and_surrogates_like_javascript() {
        assert_eq!(
            stringify(&parse("[1.0, 1e3, -0, 12345678901234567890, 0.1]").unwrap()),
            "[1,1000,0,12345678901234567000,0.1]"
        );
        assert_eq!(stringify(&parse(r#"["\ud83d"]"#).unwrap()), r#"["\ud83d"]"#);
        assert_eq!(stringify(&parse(r#"["😀"]"#).unwrap()), "[\"\u{1F600}\"]");
        assert_eq!(stringify(&parse("1e999").unwrap()), "null");
    }

    #[test]
    fn slices_by_utf16_units() {
        assert_eq!(slice("abcdef", 1, 3), "bc");
        assert_eq!(
            slice("a\u{1F600}b", 0, 2),
            lone_surrogate(0xD83D)
                .to_string()
                .replace("", "")
                .chars()
                .fold("a".to_string(), |mut s, c| {
                    s.push(c);
                    s
                })
        );
        assert_eq!(slice("abc", 0, 300), "abc");
    }

    #[test]
    fn trims_like_javascript() {
        assert_eq!(trim("\u{FEFF} x \u{A0}\n"), "x");
        assert_eq!(trim("\u{85}x"), "\u{85}x");
    }

    #[test]
    fn reports_the_same_syntax_errors_as_v8() {
        let cases = [
            ("", "Unexpected end of JSON input"),
            (
                "{",
                "Expected property name or '}' in JSON at position 1 (line 1 column 2)",
            ),
            (
                "[1",
                "Expected ',' or ']' after array element in JSON at position 2 (line 1 column 3)",
            ),
            ("[1,]", "Unexpected token ']', \"[1,]\" is not valid JSON"),
            (
                "{\"a\":1",
                "Expected ',' or '}' after property value in JSON at position 6 (line 1 column 7)",
            ),
            (
                "{\"a\"}",
                "Expected ':' after property name in JSON at position 4 (line 1 column 5)",
            ),
            (
                "{\"a\":1,}",
                "Expected double-quoted property name in JSON at position 7 (line 1 column 8)",
            ),
            ("tru", "Unexpected end of JSON input"),
            ("trux", "Unexpected token 'x', \"trux\" is not valid JSON"),
            (
                "01",
                "Unexpected number in JSON at position 1 (line 1 column 2)",
            ),
            (
                "-",
                "No number after minus sign in JSON at position 1 (line 1 column 2)",
            ),
            (
                "1.",
                "Unterminated fractional number in JSON at position 2 (line 1 column 3)",
            ),
            (
                "1e",
                "Exponent part is missing a number in JSON at position 2 (line 1 column 3)",
            ),
            (
                "\"abc",
                "Unterminated string in JSON at position 4 (line 1 column 5)",
            ),
            (
                "\"a\\x\"",
                "Bad escaped character in JSON at position 3 (line 1 column 4)",
            ),
            (
                "\"a\\u12\"",
                "Bad Unicode escape in JSON at position 6 (line 1 column 7)",
            ),
            (
                "<html><body>hello world this is long</body></html>",
                "Unexpected token '<', \"<html><bod\"... is not valid JSON",
            ),
            ("undefined", "\"undefined\" is not valid JSON"),
            (
                "{\"a\":1} x",
                "Unexpected non-whitespace character after JSON at position 8 (line 1 column 9)",
            ),
            (
                "\"a\nb\"",
                "Bad control character in string literal in JSON at position 2 (line 1 column 3)",
            ),
            (
                "{\"abcdefghijklmnop\":tru}",
                "Unexpected token '}', ...\"lmnop\":tru}\" is not valid JSON",
            ),
            (
                "aaaaaaaaaaaaaaaaaaaaaaaa?",
                "Unexpected token 'a', \"aaaaaaaaaa\"... is not valid JSON",
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(parse(input).unwrap_err(), expected, "{input:?}");
        }
    }
}
