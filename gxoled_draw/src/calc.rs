//! The OLED calculator of v0.8.0, ported from the calculator view of OLED_Customizer by 0z-zy
//! (<https://github.com/0z-zy/OLED_Customizer>, MIT licence, `src/oled/views/calculator.rs`): the same keys, the
//! same evaluation (a small recursive-descent parser for + − × ÷ and parentheses; no `eval`, nothing else is
//! accepted) and the same screen (CALC badge, expression on top, the number below), centred on 128 × 64.

use crate::faces::{Align, PIX5, SANS9};
use crate::gfx::{Canvas, Clip};
use gxoled_lib::Bitmap;

#[derive(Clone, Debug, PartialEq)]
pub struct Calculator {
    expr: String,
    current: String,
    history: String,
    just_evaluated: bool,
    new_entry: bool,
    error: Option<String>,
    last_expr: Option<String>,
    last_result: Option<f64>,
    open_parens: i32,
}

impl Default for Calculator {
    fn default() -> Self {
        Self::new()
    }
}

/// A key of the calculator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Digit(u8),
    Op(char),
    Dot,
    Open,
    Close,
    /// One key for both: opens a parenthesis, or closes one after a number or a closing parenthesis.
    Paren,
    Equals,
    Backspace,
    ClearEntry,
    Clear,
}

impl Key {
    /// The key for a typed character (`0`-`9`, `+ - * /`, `x`, `.`, `,`, `(`, `)`, `=`), if it is one.
    pub fn from_char(c: char) -> Option<Key> {
        Some(match c {
            '0'..='9' => Key::Digit(c as u8 - b'0'),
            '+' | '-' | '*' | '/' => Key::Op(c),
            'x' | 'X' | '×' => Key::Op('*'),
            '÷' => Key::Op('/'),
            '.' | ',' => Key::Dot,
            '(' => Key::Open,
            ')' => Key::Close,
            '=' => Key::Equals,
            _ => return None,
        })
    }
}

impl Calculator {
    pub fn new() -> Self {
        Self {
            expr: String::new(),
            current: "0".to_string(),
            history: String::new(),
            just_evaluated: false,
            new_entry: true,
            error: None,
            last_expr: None,
            last_result: None,
            open_parens: 0,
        }
    }

    pub fn press(&mut self, key: Key) {
        // Input that would make a line longer than these is ignored (a held key cannot grow it without bound).
        const MAX_EXPR: usize = 256;
        const MAX_ENTRY: usize = 64;
        let before = self.clone();
        self.press_unbounded(key);
        if self.expr.len() > MAX_EXPR || self.history.len() > MAX_EXPR + MAX_ENTRY || self.current.len() > MAX_ENTRY {
            *self = before;
        }
    }

    fn press_unbounded(&mut self, key: Key) {
        match key {
            Key::Digit(d) => self.append_digit(d),
            Key::Op(op) => self.apply_op(op),
            Key::Dot => self.append_dot(),
            Key::Open => self.append_paren('('),
            Key::Close => self.append_paren(')'),
            Key::Paren => {
                let closes = self.open_parens > 0 && (!self.new_entry || self.expr.ends_with(')'));
                self.append_paren(if closes { ')' } else { '(' });
            }
            Key::Equals => self.evaluate(),
            Key::Backspace => self.backspace(),
            Key::ClearEntry => self.clear_entry(),
            Key::Clear => *self = Self::new(),
        }
    }

    /// The number on the big line.
    pub fn display(&self) -> &str {
        &self.current
    }

    /// The small line: the finished expression after `=`, otherwise what has been typed so far.
    pub fn top_line(&self) -> &str {
        if !self.history.is_empty() {
            &self.history
        } else {
            &self.expr
        }
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    fn clear_entry(&mut self) {
        if self.error.is_some() || self.just_evaluated {
            *self = Self::new();
            return;
        }
        self.current = "0".to_string();
        self.new_entry = true;
    }

    fn append_digit(&mut self, d: u8) {
        if self.error.is_some() || self.just_evaluated {
            *self = Self::new();
        }
        let d = char::from(b'0' + d.min(9));
        if self.new_entry {
            self.current = d.to_string();
            self.new_entry = false;
        } else if self.current == "0" {
            self.current = d.to_string();
        } else if self.current.len() < 16 {
            self.current.push(d);
        }
    }

    fn append_dot(&mut self) {
        if self.error.is_some() || self.just_evaluated {
            *self = Self::new();
        }
        if self.new_entry {
            self.current = "0".to_string();
            self.new_entry = false;
        }
        if !self.current.contains('.') {
            self.current.push('.');
        }
    }

    fn apply_op(&mut self, op: char) {
        if self.error.is_some() {
            return;
        }
        if self.just_evaluated {
            let f = fmt(self.last_result.unwrap_or(0.0));
            self.expr = f.clone();
            self.current = f;
            self.history.clear();
            self.just_evaluated = false;
        }
        if !self.new_entry {
            self.expr.push_str(&self.current);
            self.new_entry = true;
        }
        if self.expr.ends_with(['+', '-', '*', '/']) {
            self.expr.pop();
        }
        self.expr.push(op);
    }

    fn append_paren(&mut self, ch: char) {
        if self.error.is_some() {
            return;
        }
        if ch == '(' {
            if self.just_evaluated {
                *self = Self::new();
            }
            if !self.new_entry {
                self.expr.push_str(&self.current);
                self.expr.push('*');
                self.new_entry = true;
                self.current = "0".to_string();
            } else if self.expr.ends_with(|c: char| c.is_ascii_digit() || c == ')') {
                self.expr.push('*');
            }
            self.expr.push('(');
            self.open_parens += 1;
        } else if self.open_parens > 0 {
            if !self.new_entry {
                self.expr.push_str(&self.current);
                self.new_entry = true;
                self.current = "0".to_string();
            }
            self.expr.push(')');
            self.open_parens -= 1;
        }
    }

    fn evaluate(&mut self) {
        if self.error.is_some() {
            return;
        }
        if self.just_evaluated {
            // "=" again repeats the last expression.
            if let Some(le) = self.last_expr.clone() {
                match safe_eval(&le) {
                    Ok(v) => {
                        self.last_result = Some(v);
                        self.current = fmt(v);
                        self.history = format!("{le} =");
                    }
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
            return;
        }
        if !self.new_entry {
            self.expr.push_str(&self.current);
            self.new_entry = true;
        }
        for _ in 0..self.open_parens {
            self.expr.push(')');
        }
        self.open_parens = 0;
        if self.expr.is_empty() {
            self.history = "0 =".to_string();
            self.just_evaluated = true;
            return;
        }
        match safe_eval(&self.expr) {
            Ok(v) => {
                self.history = format!("{} =", self.expr);
                self.last_expr = Some(self.expr.clone());
                self.last_result = Some(v);
                self.current = fmt(v);
                self.just_evaluated = true;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    fn backspace(&mut self) {
        if self.error.is_some() {
            *self = Self::new();
            return;
        }
        if self.just_evaluated {
            return;
        }
        if !self.new_entry {
            if self.current.len() > 1 {
                self.current.pop();
                if self.current == "-" {
                    self.current = "0".to_string();
                    self.new_entry = true;
                }
            } else {
                self.current = "0".to_string();
                self.new_entry = true;
            }
        } else if let Some(last) = self.expr.pop() {
            if last == '(' {
                self.open_parens = (self.open_parens - 1).max(0);
            } else if last == ')' {
                self.open_parens += 1;
            }
            if self.expr.ends_with(|c: char| c.is_ascii_digit() || c == '.') {
                let idx = self
                    .expr
                    .rfind(|c: char| !(c.is_ascii_digit() || c == '.'))
                    .map(|i| i + 1)
                    .unwrap_or(0);
                self.current = self.expr[idx..].to_string();
                self.expr.truncate(idx);
                self.new_entry = false;
            } else if last.is_ascii_digit() || last == '.' {
                self.current = "0".to_string();
                self.new_entry = true;
            }
        }
    }

    /// The 128 × 64 calculator screen. `comma` writes decimals with a comma (Turkish) instead of a point.
    pub fn render(&self, comma: bool) -> Bitmap {
        let sep = |s: &str| if comma { s.replace('.', ",") } else { s.to_string() };
        let mut c = Bitmap::new(128, 40, false);
        // Inverted CALC badge.
        c.fill_rounded_rect(1, 2, 22, 9, true);
        PIX5.draw(&mut c, 12, 4, "CALC", Align::Center, false);
        let top = self.top_line();
        if !top.is_empty() {
            let mut shown = sep(top);
            while PIX5.width(&shown) > 128 - 28 && shown.chars().count() > 1 {
                shown.remove(0);
            }
            PIX5.draw_clipped(&mut c, 126, 4, &shown, Align::Right, true, Clip::new(25, 0, 103, 14));
        }
        c.hline(0, 127, 13, true);
        match &self.error {
            Some(err) => {
                SANS9.draw(&mut c, 125, 23, err, Align::Right, true);
            }
            None => {
                let mut num = sep(&self.current);
                while PIX5.width(&num) * 2 > 128 - 6 && num.chars().count() > 1 {
                    num.remove(0);
                }
                PIX5.draw_double(&mut c, 125, 22, &num, Align::Right, true);
            }
        }
        let mut screen = Bitmap::new(128, 64, false);
        screen.blit(&c, 0, 12, false);
        screen
    }
}

/// Integers without decimals; others with up to 8 decimals, trailing zeros removed.
fn fmt(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e14 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.8}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn safe_eval(expr: &str) -> Result<f64, &'static str> {
    let tokens = tokenize(expr)?;
    let mut pos = 0usize;
    let res = parse_expr(&tokens, &mut pos, 0)?;
    if pos < tokens.len() {
        return Err("SYNTAX");
    }
    if !res.is_finite() {
        return Err("OVERFLOW");
    }
    Ok(res)
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Op(char),
    LParen,
    RParen,
}

fn tokenize(expr: &str) -> Result<Vec<Tok>, &'static str> {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' => i += 1,
            '+' | '-' | '*' | '/' => {
                out.push(Tok::Op(c));
                i += 1;
            }
            '(' => {
                out.push(Tok::LParen);
                i += 1;
            }
            ')' => {
                out.push(Tok::RParen);
                i += 1;
            }
            c if c.is_ascii_digit() || c == '.' => {
                let start = i;
                let mut dot = false;
                while i < chars.len() && (chars[i].is_ascii_digit() || (chars[i] == '.' && !dot)) {
                    dot |= chars[i] == '.';
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                out.push(Tok::Num(s.parse().map_err(|_| "ERROR")?));
            }
            _ => return Err("ERROR"),
        }
    }
    Ok(out)
}

/// Nesting deeper than this is refused (a typed expression never gets near it; it bounds the recursion).
const MAX_DEPTH: usize = 64;

fn parse_expr(toks: &[Tok], pos: &mut usize, depth: usize) -> Result<f64, &'static str> {
    let mut left = parse_term(toks, pos, depth)?;
    while let Some(Tok::Op(op @ ('+' | '-'))) = toks.get(*pos) {
        *pos += 1;
        let right = parse_term(toks, pos, depth)?;
        left = if *op == '+' { left + right } else { left - right };
    }
    Ok(left)
}

fn parse_term(toks: &[Tok], pos: &mut usize, depth: usize) -> Result<f64, &'static str> {
    let mut left = parse_factor(toks, pos, depth)?;
    while let Some(Tok::Op(op @ ('*' | '/'))) = toks.get(*pos) {
        *pos += 1;
        let right = parse_factor(toks, pos, depth)?;
        if *op == '/' {
            if right == 0.0 {
                return Err("DIV/0!");
            }
            left /= right;
        } else {
            left *= right;
        }
    }
    Ok(left)
}

fn parse_factor(toks: &[Tok], pos: &mut usize, depth: usize) -> Result<f64, &'static str> {
    if depth > MAX_DEPTH {
        return Err("SYNTAX");
    }
    match toks.get(*pos) {
        Some(Tok::Op('-')) => {
            *pos += 1;
            Ok(-parse_factor(toks, pos, depth + 1)?)
        }
        Some(Tok::Op('+')) => {
            *pos += 1;
            parse_factor(toks, pos, depth + 1)
        }
        Some(Tok::LParen) => {
            *pos += 1;
            let v = parse_expr(toks, pos, depth + 1)?;
            if toks.get(*pos) != Some(&Tok::RParen) {
                return Err("PAREN");
            }
            *pos += 1;
            Ok(v)
        }
        Some(Tok::Num(n)) => {
            *pos += 1;
            Ok(*n)
        }
        _ => Err("ERROR"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(keys: &str) -> Calculator {
        let mut c = Calculator::new();
        for ch in keys.chars() {
            c.press(Key::from_char(ch).unwrap());
        }
        c
    }

    #[test]
    fn the_example_of_the_design() {
        let c = typed("(128+40)*2=");
        assert_eq!(c.display(), "336");
        assert_eq!(c.top_line(), "(128+40)*2 =");
        assert_eq!(c.error(), None);
    }

    #[test]
    fn precedence_decimals_and_errors() {
        assert_eq!(typed("2+3*4=").display(), "14");
        assert_eq!(typed("1.5*4=").display(), "6");
        assert_eq!(typed("10/4=").display(), "2.5");
        assert_eq!(typed("7/0=").error(), Some("DIV/0!"));
        assert_eq!(typed("(2+3=").display(), "5", "open parentheses are closed by =");
        let mut c = typed("2*3=");
        c.press(Key::Equals);
        assert_eq!(c.display(), "6", "= again repeats");
        c.press(Key::Op('+'));
        c.press(Key::Digit(4));
        c.press(Key::Equals);
        assert_eq!(c.display(), "10", "an operator continues from the result");
    }

    #[test]
    fn one_parenthesis_key_opens_and_closes() {
        let mut c = Calculator::new();
        c.press(Key::Paren);
        for k in "128+40".chars() {
            c.press(Key::from_char(k).unwrap());
        }
        c.press(Key::Paren);
        for k in "*2=".chars() {
            c.press(Key::from_char(k).unwrap());
        }
        assert_eq!(c.display(), "336");
    }

    #[test]
    fn editing_keys() {
        let mut c = typed("123");
        c.press(Key::Backspace);
        assert_eq!(c.display(), "12");
        c.press(Key::ClearEntry);
        assert_eq!(c.display(), "0");
        c.press(Key::Clear);
        assert_eq!(c, Calculator::new());
        assert_eq!(Key::from_char('a'), None);
    }

    #[test]
    fn hostile_input_is_bounded() {
        assert_eq!(safe_eval(&"(".repeat(10_000)), Err("SYNTAX"));
        assert_eq!(safe_eval(&"-".repeat(10_000)), Err("SYNTAX"));
        assert!(safe_eval("1e5").is_err(), "only digits, points and the four operators");
        let mut c = Calculator::new();
        for _ in 0..100 {
            c.press(Key::Digit(9));
        }
        assert_eq!(c.display().len(), 16, "at most 16 digits");
    }

    #[test]
    fn the_screen_shows_the_number_with_the_chosen_separator() {
        let c = typed("10/4=");
        let point = c.render(false);
        let comma = c.render(true);
        assert_eq!((point.w, point.h), (128, 64));
        assert_ne!(point, comma);
        let err = typed("1/0=").render(false);
        assert!(err.data.iter().filter(|p| *p).count() > 40);
    }

    #[test]
    fn a_held_key_cannot_grow_the_expression_without_bound() {
        let mut c = Calculator::new();
        for _ in 0..10_000 {
            c.press(Key::Open);
            c.press(Key::Digit(1));
            c.press(Key::Op('+'));
        }
        assert!(c.top_line().len() <= 256, "{}", c.top_line().len());
        let _ = c.render(false);
        c.press(Key::Clear);
        assert_eq!(c, Calculator::new());
    }
}
