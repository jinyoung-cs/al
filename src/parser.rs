//! Recursive-descent parser. Precedence, loosest → tightest:
//! binding `=`  <  `,` (record / match-arms)  <  `== < >`  <  `+ -`  <  `* /`
//! <  `^`  <  application & `.`  <  atom.
//!
//! MVP limitations: lambda params are a single `ident` or `ident: Tag`
//! (no product params); type annotations after `:` are parsed and discarded.

use crate::ast::Arm;
use crate::ast::BinOp;
use crate::ast::Expr;
use crate::ast::Field;
use crate::lexer::Tok;

pub fn parse(toks: Vec<Tok>) -> anyhow::Result<Vec<Expr>> {
    Parser { toks, pos: 0 }.program()
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

enum Segment {
    Arm(Arm),
    Field(Field),
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos]
    }

    fn bump(&mut self) -> Tok {
        let tok = self.toks[self.pos].clone();
        self.pos += 1;
        tok
    }

    fn eat(&mut self, tok: &Tok) -> bool {
        if self.peek() == tok {
            self.pos += 1;
            return true;
        }
        false
    }

    fn expect(&mut self, tok: &Tok) -> anyhow::Result<()> {
        anyhow::ensure!(self.eat(tok), "expected {tok:?}, found {:?}", self.peek());
        Ok(())
    }

    fn skip_seps(&mut self) {
        while matches!(self.peek(), Tok::Sep) {
            self.pos += 1;
        }
    }

    fn program(&mut self) -> anyhow::Result<Vec<Expr>> {
        let mut stmts = Vec::new();
        self.skip_seps();
        while !matches!(self.peek(), Tok::Eof) {
            stmts.push(self.statement()?);
            self.skip_seps();
        }
        Ok(stmts)
    }

    /// `ident (: type)? = expr`  |  bare expression.
    fn statement(&mut self) -> anyhow::Result<Expr> {
        if let Some(name) = self.binding_ahead() {
            self.pos += 1; // name
            if self.eat(&Tok::Colon) {
                self.skip_type();
            }
            self.expect(&Tok::Eq)?;
            let value = self.sum()?;
            return Ok(Expr::Bind(name, Box::new(value)));
        }
        self.sum()
    }

    /// `A | B | ...` — sum former, looser than `,` so each variant may itself
    /// be a product. A lone term passes through unwrapped.
    fn sum(&mut self) -> anyhow::Result<Expr> {
        let first = self.comma()?;
        if !matches!(self.peek(), Tok::Pipe) {
            return Ok(first);
        }
        let mut variants = vec![first];
        while self.eat(&Tok::Pipe) {
            variants.push(self.comma()?);
        }
        Ok(Expr::Sum(variants))
    }

    /// Detects `Ident (: type)? =` at the cursor; returns the binder name.
    fn binding_ahead(&self) -> Option<String> {
        let Tok::Ident(name) = self.peek() else {
            return None;
        };
        let mut idx = self.pos + 1;
        if matches!(self.toks.get(idx), Some(Tok::Colon)) {
            idx += 1;
            let mut depth = 0i32;
            loop {
                match self.toks.get(idx)? {
                    Tok::LParen => depth += 1,
                    Tok::RParen => depth -= 1,
                    Tok::Eq if depth == 0 => break,
                    Tok::Sep | Tok::Arrow | Tok::Comma | Tok::Eof if depth == 0 => return None,
                    _ => {}
                }
                idx += 1;
            }
        } else if !matches!(self.toks.get(idx), Some(Tok::Eq)) {
            return None;
        }
        Some(name.clone())
    }

    fn skip_type(&mut self) {
        let mut depth = 0i32;
        loop {
            match self.peek() {
                Tok::LParen => depth += 1,
                Tok::RParen => depth -= 1,
                Tok::Eq | Tok::Sep | Tok::Eof if depth == 0 => break,
                _ => {}
            }
            self.pos += 1;
        }
    }

    /// `,`-separated segments. All-arms → Lambda; otherwise → Record (or the
    /// bare value when a single unlabeled field).
    fn comma(&mut self) -> anyhow::Result<Expr> {
        let mut segs = vec![self.segment()?];
        while self.eat(&Tok::Comma) {
            segs.push(self.segment()?);
        }

        if segs.iter().all(|seg| matches!(seg, Segment::Arm(_))) {
            let arms = segs
                .into_iter()
                .map(|seg| match seg {
                    Segment::Arm(arm) => arm,
                    Segment::Field(_) => unreachable!(),
                })
                .collect();
            return Ok(Expr::Lambda(arms));
        }

        let fields: Vec<Field> = segs
            .into_iter()
            .map(|seg| match seg {
                Segment::Field(field) => Ok(field),
                Segment::Arm(_) => anyhow::bail!("cannot mix match arms with record fields"),
            })
            .collect::<anyhow::Result<_>>()?;

        if let [Field { label: None, .. }] = fields.as_slice() {
            return Ok(fields.into_iter().next().unwrap().value);
        }
        // Field shorthand: in a multi-field record, a lone variable `foo`
        // labels itself — `foo` becomes `foo: foo`.
        let fields = fields
            .into_iter()
            .map(|field| match field {
                Field { label: None, value: Expr::Var(name) } => {
                    Field { label: Some(name.clone()), value: Expr::Var(name) }
                }
                other => other,
            })
            .collect();
        Ok(Expr::Record(fields))
    }

    /// One comma-segment: a match arm `pat -> body`, a labeled field
    /// `label: value`, or a bare value. Arm forms (which need `->`) are tried
    /// first, so `base: 8` falls through to a field.
    fn segment(&mut self) -> anyhow::Result<Segment> {
        if let Some(arm) = self.try_arm()? {
            return Ok(Segment::Arm(arm));
        }
        if let Tok::Ident(name) = self.peek().clone()
            && matches!(self.toks.get(self.pos + 1), Some(Tok::Colon))
        {
            self.pos += 2;
            let value = self.arm_body()?;
            return Ok(Segment::Field(Field { label: Some(name), value }));
        }
        Ok(Segment::Field(Field { label: None, value: self.arm_body()? }))
    }

    /// `ident -> body` or `ident: Tag -> body`. Consumes nothing if no arrow.
    fn try_arm(&mut self) -> anyhow::Result<Option<Arm>> {
        let Tok::Ident(name) = self.peek().clone() else {
            return Ok(None);
        };
        if matches!(self.toks.get(self.pos + 1), Some(Tok::Arrow)) {
            self.pos += 2;
            let body = self.arm_body()?;
            // PascalCase head => bare nullary-tag arm (`True -> ...`); otherwise
            // a catch-all binder arm (`n -> ...`).
            let arm = match name.chars().next() {
                Some(first) if first.is_uppercase() => {
                    Arm { bind: None, tag: Some(name), body: Box::new(body) }
                }
                _ => Arm { bind: Some(name), tag: None, body: Box::new(body) },
            };
            return Ok(Some(arm));
        }
        if matches!(self.toks.get(self.pos + 1), Some(Tok::Colon))
            && let Some(Tok::Ident(tag)) = self.toks.get(self.pos + 2).cloned()
            && matches!(self.toks.get(self.pos + 3), Some(Tok::Arrow))
        {
            self.pos += 4;
            let body = self.arm_body()?;
            return Ok(Some(Arm { bind: Some(name), tag: Some(tag), body: Box::new(body) }));
        }
        Ok(None)
    }

    /// An arm/field body: a curried lambda or an arithmetic expression. Never
    /// consumes a top-level `,` (that separates sibling arms / fields).
    fn arm_body(&mut self) -> anyhow::Result<Expr> {
        match self.try_arm()? {
            Some(arm) => Ok(Expr::Lambda(vec![arm])),
            None => self.compare(),
        }
    }

    fn compare(&mut self) -> anyhow::Result<Expr> {
        let mut lhs = self.add_sub()?;
        loop {
            let op = match self.peek() {
                Tok::EqEq => BinOp::Eq,
                Tok::Lt => BinOp::Lt,
                Tok::Gt => BinOp::Gt,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.add_sub()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn add_sub(&mut self) -> anyhow::Result<Expr> {
        let mut lhs = self.mul_div()?;
        loop {
            let op = match self.peek() {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.mul_div()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn mul_div(&mut self) -> anyhow::Result<Expr> {
        let mut lhs = self.pow()?;
        loop {
            let op = match self.peek() {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::Percent => BinOp::Mod,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.pow()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn pow(&mut self) -> anyhow::Result<Expr> {
        if self.eat(&Tok::Minus) {
            return Ok(Expr::Neg(Box::new(self.pow()?)));
        }
        let base = self.postfix()?;
        if self.eat(&Tok::Caret) {
            let exp = self.pow()?; // right-associative
            return Ok(Expr::Bin(BinOp::Pow, Box::new(base), Box::new(exp)));
        }
        Ok(base)
    }

    /// Application (`f x`, `f(x)`) and projection / reverse-apply (`a.b`).
    fn postfix(&mut self) -> anyhow::Result<Expr> {
        let mut expr = self.atom()?;
        loop {
            if self.eat(&Tok::Dot) {
                let rhs = self.atom()?;
                expr = Expr::Dot(Box::new(expr), Box::new(rhs));
            } else if self.starts_atom() {
                let arg = self.atom()?;
                expr = Expr::Apply(Box::new(expr), Box::new(arg));
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn starts_atom(&self) -> bool {
        matches!(
            self.peek(),
            Tok::Int(_)
                | Tok::Str(_)
                | Tok::Ident(_)
                | Tok::LParen
                | Tok::LBrace
                | Tok::LBracket
        )
    }

    fn atom(&mut self) -> anyhow::Result<Expr> {
        match self.bump() {
            Tok::Int(value) => Ok(Expr::Int(value)),
            Tok::Str(value) => Ok(Expr::Str(value)),
            Tok::Ident(name) if name == "import" => {
                let Tok::Str(path) = self.bump() else {
                    anyhow::bail!("import expects a string path");
                };
                Ok(Expr::Import(path))
            }
            Tok::Ident(name) => Ok(match name.chars().next() {
                Some(first) if first.is_uppercase() => Expr::Tag(name),
                _ => Expr::Var(name),
            }),
            Tok::LParen => {
                if self.eat(&Tok::RParen) {
                    return Ok(Expr::Unit);
                }
                let inner = self.sum()?;
                self.expect(&Tok::RParen)?;
                Ok(inner)
            }
            Tok::LBrace => {
                let mut stmts = Vec::new();
                self.skip_seps();
                while !matches!(self.peek(), Tok::RBrace) {
                    stmts.push(self.statement()?);
                    self.skip_seps();
                }
                self.expect(&Tok::RBrace)?;
                Ok(Expr::Block(stmts))
            }
            Tok::LBracket => {
                let mut items = Vec::new();
                self.skip_seps();
                if !matches!(self.peek(), Tok::RBracket) {
                    items.push(self.compare()?);
                    while self.eat(&Tok::Comma) {
                        self.skip_seps();
                        items.push(self.compare()?);
                    }
                }
                self.skip_seps();
                self.expect(&Tok::RBracket)?;
                Ok(Expr::List(items))
            }
            other => anyhow::bail!("unexpected token {other:?}"),
        }
    }
}
