use std::iter::Peekable;
use std::str::Chars;

enum Expr {
    Num(f64),
    Neg(Box<Expr>),
    Bin(Box<Expr>, char, Box<Expr>),
}

struct Parser<'a> {
    chars: Peekable<Chars<'a>>,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Parser { chars: src.chars().peekable() }
    }

    fn skip_spaces(&mut self) {
        while self.chars.peek() == Some(&' ') {
            self.chars.next();
        }
    }

    fn eat(&mut self, options: &str) -> Option<char> {
        self.skip_spaces();
        let c = *self.chars.peek()?;
        if options.contains(c) {
            self.chars.next();
            Some(c)
        } else {
            None
        }
    }

    fn expr(&mut self) -> Result<Expr, String> {
        let mut left = self.term()?;
        while let Some(op) = self.eat("+-") {
            let right = self.term()?;
            left = Expr::Bin(Box::new(left), op, Box::new(right));
        }
        Ok(left)
    }

    fn term(&mut self) -> Result<Expr, String> {
        let mut left = self.factor()?;
        while let Some(op) = self.eat("*/") {
            let right = self.factor()?;
            left = Expr::Bin(Box::new(left), op, Box::new(right));
        }
        Ok(left)
    }

    fn factor(&mut self) -> Result<Expr, String> {
        if self.eat("-").is_some() {
            return Ok(Expr::Neg(Box::new(self.factor()?)));
        }
        if self.eat("(").is_some() {
            let inner = self.expr()?;
            return match self.eat(")") {
                Some(_) => Ok(inner),
                None => Err("expected )".to_string()),
            };
        }
        self.number()
    }

    fn number(&mut self) -> Result<Expr, String> {
        self.skip_spaces();
        let mut value = 0.0;
        let mut seen = false;
        while let Some(d) = self.chars.peek().and_then(|c| c.to_digit(10)) {
            value = value * 10.0 + d as f64;
            seen = true;
            self.chars.next();
        }
        if seen {
            Ok(Expr::Num(value))
        } else {
            match self.chars.peek() {
                Some(c) => Err(format!("unexpected {c}")),
                None => Err("unexpected end".to_string()),
            }
        }
    }
}

fn eval(e: &Expr) -> Result<f64, String> {
    match e {
        Expr::Num(n) => Ok(*n),
        Expr::Neg(inner) => Ok(-eval(inner)?),
        Expr::Bin(l, op, r) => {
            let (l, r) = (eval(l)?, eval(r)?);
            match op {
                '+' => Ok(l + r),
                '-' => Ok(l - r),
                '*' => Ok(l * r),
                '/' if r == 0.0 => Err("division by zero".to_string()),
                '/' => Ok(l / r),
                _ => unreachable!(),
            }
        }
    }
}

fn run(src: &str) -> Result<f64, String> {
    let mut p = Parser::new(src);
    let e = p.expr()?;
    p.skip_spaces();
    if let Some(c) = p.chars.next() {
        return Err(format!("unexpected {c}"));
    }
    eval(&e)
}

fn main() {
    for src in ["1 + 2 * 3", "(1+2)*3 - -4", "10 / 4", "8 / (3 - 3)", "2 * (3 + ", "7 & 2", ""] {
        match run(src) {
            Ok(v) => println!("{src} = {v}"),
            Err(e) => println!("{src} -> {e}"),
        }
    }
}
