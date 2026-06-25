//! Recursive-descent parser. Precedence, loosest → tightest:
//! binding `=`  <  trait bound `&`  <  `,` (record / match-arms)  <  `== < >`
//! <  `+ -`  <  `* /`  <  `^`  <  application & `.`  <  atom.
//!
//! Type annotations after `:` are kept (the checker reads them); a parameter
//! may be `ident: Type`, a destructured product `(a, b: T) -> …`, or carry an
//! explicit capture group `[a, b](…) -> …`.

use crate::ast::Arm;
use crate::ast::BinOp;
use crate::ast::Expr;
use crate::ast::Field;
use crate::ast::Param;
use crate::lexer::Tok;

/// Bound on parser recursion depth, to reject pathologically nested input with
/// an error instead of overflowing the native stack.
const MAX_NESTING: usize = 1_000;

pub fn parse(toks: Vec<Tok>) -> anyhow::Result<Vec<Expr>> {
    let close_of = paren_matches(&toks);
    Parser {
        toks,
        pos: 0,
        close_of,
        depth: 0,
        no_block_arg: false,
    }
    .program()
}

/// Precompute, for each `(` index, the index of its matching `)` — so arm
/// lookahead is O(1) instead of re-scanning (which made nested parens O(n²)).
fn paren_matches(toks: &[Tok]) -> Vec<Option<usize>> {
    let mut close_of = vec![None; toks.len()];
    let mut stack = Vec::new();
    for (idx, tok) in toks.iter().enumerate() {
        match tok {
            Tok::LParen => stack.push(idx),
            Tok::RParen => {
                if let Some(open) = stack.pop() {
                    close_of[open] = Some(idx);
                }
            }
            _ => {}
        }
    }
    close_of
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
    close_of: Vec<Option<usize>>,
    depth: usize,
    /// While parsing an `if`/`else if` condition, a `{` opens the branch block,
    /// so application must not swallow it as a (lazy-block) argument.
    no_block_arg: bool,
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
        anyhow::ensure!(self.eat(tok), "expected {tok}, found {}", self.peek());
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
            let annotation = if self.eat(&Tok::Colon) {
                Some(Box::new(self.sum()?))
            } else {
                None
            };
            self.expect(&Tok::Eq)?;
            let value = self.bounded()?;
            return Ok(Expr::Bind(name, annotation, Box::new(value)));
        }
        self.sum()
    }

    /// A binding value with an optional trailing constraint clause:
    /// `value & a: Ord, b: Show`. Each constraint bounds a type variable by a
    /// trait. The `&` is looser than everything in `sum`, so it attaches to the
    /// whole function value.
    fn bounded(&mut self) -> anyhow::Result<Expr> {
        let value = self.sum()?;
        if !self.eat(&Tok::Amp) {
            return Ok(value);
        }
        let mut bounds = vec![self.constraint()?];
        while self.eat(&Tok::Comma) {
            bounds.push(self.constraint()?);
        }
        Ok(Expr::Bound(Box::new(value), bounds))
    }

    /// One constraint `var: Trait` — a lowercase type variable bounded by a
    /// PascalCase trait (dictionary) name.
    fn constraint(&mut self) -> anyhow::Result<(String, String)> {
        let Tok::Ident(var) = self.bump() else {
            anyhow::bail!("expected a type variable before `:` in a constraint");
        };
        self.expect(&Tok::Colon)?;
        let Tok::Ident(trait_name) = self.bump() else {
            anyhow::bail!("expected a trait name after `:` in a constraint");
        };
        Ok((var, trait_name))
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
                    Tok::LParen | Tok::LBracket | Tok::LBrace => depth += 1,
                    Tok::RParen | Tok::RBracket | Tok::RBrace => depth -= 1,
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

    /// `,`-separated segments. All-arms → Lambda; otherwise → Record (or the
    /// bare value when a single unlabeled field).
    fn comma(&mut self) -> anyhow::Result<Expr> {
        let mut segs = vec![self.segment()?];
        while self.eat(&Tok::Comma) {
            segs.push(self.segment()?);
        }

        // All-arms => a match (a product of handler functions). A single arm
        // alongside other fields is not a match — it's a lambda *value* sitting
        // in a product, e.g. `filter(x -> x < 5, xs)`. So coerce lone arms to
        // single-arm-lambda field values when any field is present.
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
                Segment::Field(field) => field,
                Segment::Arm(arm) => Field {
                    label: None,
                    value: Expr::Lambda(vec![arm]),
                },
            })
            .collect();

        if let [Field { label: None, .. }] = fields.as_slice() {
            return Ok(fields.into_iter().next().unwrap().value);
        }
        // Field shorthand: in a multi-field record, a lone variable `foo`
        // labels itself — `foo` becomes `foo: foo`.
        let fields = fields
            .into_iter()
            .map(|field| match field {
                Field {
                    label: None,
                    value: Expr::Var(name),
                } => Field {
                    label: Some(name.clone()),
                    value: Expr::Var(name),
                },
                other => other,
            })
            .collect();
        Ok(Expr::Record(fields))
    }

    /// One comma-segment: a bare match arm (`n -> ...`, `Tag -> ...`), a labeled
    /// field `label: value`, or a bare value. A *parenthesized* lambda
    /// (`(a, b) -> ...`) is a complete expression, so it becomes a field value
    /// rather than a match arm — it can sit alongside other product members.
    fn segment(&mut self) -> anyhow::Result<Segment> {
        // An arm headed by an ident (`n ->`, `x: Tag ->`) or by a parenthesized
        // parameter list (`(a, b) ->`) is a match-arm segment. Detecting the
        // paren form here keeps `((a,b) -> x, c -> y)` a match, consistent with
        // bare-ident arms.
        let paren_arm = matches!(self.peek(), Tok::LParen)
            && self
                .matching_paren(self.pos)
                .is_some_and(|end| self.paren_arm_arrow(end));
        // A literal-pattern arm: `"+" -> ...` / `0 -> ...`.
        let literal_arm = matches!(self.peek(), Tok::Int(_) | Tok::Str(_))
            && matches!(self.toks.get(self.pos + 1), Some(Tok::Arrow));
        if (matches!(self.peek(), Tok::Ident(_)) || paren_arm || literal_arm)
            && let Some(arm) = self.try_arm()?
        {
            return Ok(Segment::Arm(arm));
        }
        // A labeled record field uses `=`: `label = value` (the value may carry
        // its own `: Type` ascription, e.g. `x = 5: Int`). Labels are
        // lowercase — a PascalCase `Name = ...` is not a field (it disambiguates
        // a type in annotation position from a record field).
        if let Tok::Ident(name) = self.peek().clone()
            && name
                .chars()
                .next()
                .is_some_and(|c| c.is_lowercase() || c == '_')
            && matches!(self.toks.get(self.pos + 1), Some(Tok::Eq))
        {
            self.pos += 2;
            let value = self.arm_body()?;
            return Ok(Segment::Field(Field {
                label: Some(name),
                value,
            }));
        }
        Ok(Segment::Field(Field {
            label: None,
            value: self.arm_body()?,
        }))
    }

    /// A lambda arm. Three shapes, all ending in `-> body`:
    ///   `n -> ...`            simple binder / nullary tag
    ///   `x: Tag -> ...`       payload-binding match arm
    ///   `(a, b: T, ...) -> ...`  product-destructuring parameter list
    /// Consumes nothing if the lookahead is not an arm.
    fn try_arm(&mut self) -> anyhow::Result<Option<Arm>> {
        // Explicit capture group `[a, b]` before the params. Present only when
        // the matching `]` is followed by an arm head — a bare list `[1, 2]` is
        // never followed by `(params) ->` or `ident ->`, so there is no clash.
        let captures = if matches!(self.peek(), Tok::LBracket) && self.capture_group_ahead() {
            Some(self.capture_group()?)
        } else {
            None
        };
        let mut arm = match self.try_arm_inner()? {
            Some(arm) => arm,
            // A capture group with no arm body is a parse error — we already
            // committed to consuming it above (only when an arm head follows).
            None if captures.is_some() => {
                anyhow::bail!("expected a lambda after a capture group `[...]`")
            }
            None => return Ok(None),
        };
        arm.captures = captures;
        Ok(Some(arm))
    }

    /// Whether a `[` at the cursor opens a capture group (vs. a list literal):
    /// true when the matching `]` is followed by an arm head — `(`, `()`, or an
    /// `ident` that begins a `->`/`: Tag ->` arm.
    fn capture_group_ahead(&self) -> bool {
        let Some(close) = self.matching_bracket(self.pos) else {
            return false;
        };
        match self.toks.get(close + 1) {
            Some(Tok::LParen) => true,
            Some(Tok::Ident(_)) => {
                matches!(self.toks.get(close + 2), Some(Tok::Arrow | Tok::Colon))
            }
            _ => false,
        }
    }

    /// Parse `[a, b, c]` into the capture name list. An empty group `[]` is
    /// valid — it captures nothing beyond the root scope.
    fn capture_group(&mut self) -> anyhow::Result<Vec<String>> {
        self.expect(&Tok::LBracket)?;
        let mut names = Vec::new();
        if !matches!(self.peek(), Tok::RBracket) {
            loop {
                let Tok::Ident(name) = self.bump() else {
                    anyhow::bail!("expected a capture name in `[...]`");
                };
                names.push(name);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
        }
        self.expect(&Tok::RBracket)?;
        Ok(names)
    }

    /// Index of the `]` matching the `[` at `open`, by a local bracket-depth
    /// scan (only parens are precomputed). Capture groups are short, so the
    /// scan is cheap; nesting of any bracket kind is balanced correctly.
    fn matching_bracket(&self, open: usize) -> Option<usize> {
        let mut depth = 0i32;
        for (offset, tok) in self.toks[open..].iter().enumerate() {
            match tok {
                Tok::LBracket => depth += 1,
                Tok::RBracket => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(open + offset);
                    }
                }
                Tok::Eof => return None,
                _ => {}
            }
        }
        None
    }

    fn try_arm_inner(&mut self) -> anyhow::Result<Option<Arm>> {
        // Parenthesized parameter list: `(params) ->` or `(params): Ret ->`.
        if matches!(self.peek(), Tok::LParen)
            && let Some(end) = self.matching_paren(self.pos)
            && self.paren_arm_arrow(end)
        {
            self.pos += 1; // (
            // `() -> body` is a nullary lambda — one Unit parameter.
            let mut params = Vec::new();
            if !matches!(self.peek(), Tok::RParen) {
                params.push(self.param_hint()?);
                while self.eat(&Tok::Comma) {
                    params.push(self.param_hint()?);
                }
            }
            self.expect(&Tok::RParen)?;
            self.expect(&Tok::Arrow)?;
            let body = self.arm_body()?;
            return Ok(Some(Arm {
                captures: None,
                params,
                body: Box::new(body),
            }));
        }

        // Literal pattern arm: `"+" -> ...`, `0 -> ...` — match a singleton
        // value by equality.
        if matches!(self.peek(), Tok::Int(_) | Tok::Str(_))
            && matches!(self.toks.get(self.pos + 1), Some(Tok::Arrow))
        {
            let lit = match self.bump() {
                Tok::Int(value) => Expr::Int(value),
                Tok::Str(value) => Expr::Str(value),
                _ => unreachable!(),
            };
            self.expect(&Tok::Arrow)?;
            let body = self.arm_body()?;
            let param = Param {
                bind: None,
                tag: None,
                lit: Some(lit),
                type_hint: false,
                ann: None,
            };
            return Ok(Some(Arm {
                captures: None,
                params: vec![param],
                body: Box::new(body),
            }));
        }

        // Single bare parameter: `n ->` or `x: Tag ->`.
        let Tok::Ident(_) = self.peek() else {
            return Ok(None);
        };
        let single_arrow = matches!(self.toks.get(self.pos + 1), Some(Tok::Arrow));
        // `x: Tag ->` is a payload-binding arm only when the tag is PascalCase
        // (a constructor). `label: var ->` with a lowercase name is a labeled
        // record field whose value is a lambda, not an arm — leave it to the
        // field path so `(show: n -> n + 1)` stays a record.
        let tagged_arrow = matches!(self.toks.get(self.pos + 1), Some(Tok::Colon))
            && matches!(self.toks.get(self.pos + 2),
                Some(Tok::Ident(tag)) if tag.chars().next().is_some_and(char::is_uppercase))
            && matches!(self.toks.get(self.pos + 3), Some(Tok::Arrow));
        if single_arrow || tagged_arrow {
            let param = self.param()?;
            self.expect(&Tok::Arrow)?;
            let body = self.arm_body()?;
            return Ok(Some(Arm {
                captures: None,
                params: vec![param],
                body: Box::new(body),
            }));
        }
        Ok(None)
    }

    /// Whether the `)` matching the `(` at `open`, found at `close`, is followed
    /// by `->` — i.e. this is a lambda parameter list `(params) -> body`.
    fn paren_arm_arrow(&self, close: usize) -> bool {
        matches!(self.toks.get(close + 1), Some(Tok::Arrow))
    }

    /// One parameter: `name`, `name: Tag` (PascalCase head with no binder is a
    /// nullary tag pattern, e.g. `True`). The annotation is a runtime dispatch
    /// guard (`type_hint: false`).
    fn param(&mut self) -> anyhow::Result<Param> {
        self.param_inner(false)
    }

    /// Like `param`, but marks the annotation as a type hint (`type_hint: true`)
    /// so the runtime treats it as a gradual annotation rather than a dispatch guard.
    /// Used for parenthesized function-parameter lists `(name: Type) ->`.
    fn param_hint(&mut self) -> anyhow::Result<Param> {
        self.param_inner(true)
    }

    fn param_inner(&mut self, type_hint: bool) -> anyhow::Result<Param> {
        let Tok::Ident(name) = self.bump() else {
            anyhow::bail!("expected parameter name");
        };
        if self.eat(&Tok::Colon) {
            // Parse the full annotation as a type expression (`Int`, `List(a)`,
            // `Map(k, v)`, `(a) -> b`). `tag` carries the simple-ident head for
            // runtime dispatch; `ann` carries the whole expression for the checker.
            // Only a parenthesized hint param may carry a function-type arrow; a
            // bare dispatch arm (`n: Circle -> body`) must leave `->` to the body.
            let ann = if type_hint {
                self.type_ann()?
            } else {
                self.postfix()?
            };
            let tag = match &ann {
                Expr::Tag(name) | Expr::Var(name) => Some(name.clone()),
                Expr::Apply(head, _) => match head.as_ref() {
                    Expr::Tag(name) | Expr::Var(name) => Some(name.clone()),
                    _ => None,
                },
                _ => None,
            };
            return Ok(Param {
                bind: Some(name),
                tag,
                lit: None,
                type_hint,
                ann: Some(Box::new(ann)),
            });
        }
        // `_` is the wildcard — matches anything, binds nothing.
        if name == "_" {
            return Ok(Param {
                bind: None,
                tag: None,
                lit: None,
                type_hint: false,
                ann: None,
            });
        }
        // PascalCase, no annotation => a nullary tag pattern (`True ->`).
        match name.chars().next() {
            Some(first) if first.is_uppercase() => Ok(Param {
                bind: None,
                tag: Some(name),
                lit: None,
                type_hint: false,
                ann: None,
            }),
            _ => Ok(Param {
                bind: Some(name),
                tag: None,
                lit: None,
                type_hint: false,
                ann: None,
            }),
        }
    }

    /// A type annotation: an applied/atomic type (`Int`, `List(a)`) optionally
    /// followed by `-> result`, making a function type. The arrow is right
    /// associative (`(a) -> (b) -> c`). Encoded as a single-arm `Lambda` so the
    /// checker reads it as `Type::Fn`; the parameter type rides in the arm.
    fn type_ann(&mut self) -> anyhow::Result<Expr> {
        let head = self.postfix()?;
        if !self.eat(&Tok::Arrow) {
            return Ok(head);
        }
        let result = self.type_ann()?;
        let param = Param {
            bind: None,
            tag: None,
            lit: None,
            type_hint: true,
            ann: Some(Box::new(head)),
        };
        Ok(Expr::Lambda(vec![Arm {
            captures: None,
            params: vec![param],
            body: Box::new(result),
        }]))
    }

    /// Index of the `)` matching the `(` at `open` — O(1) via the precomputed
    /// table.
    fn matching_paren(&self, open: usize) -> Option<usize> {
        self.close_of.get(open).copied().flatten()
    }

    /// An arm/field body: a curried lambda or an arithmetic expression. Never
    /// consumes a top-level `,` (that separates sibling arms / fields).
    fn arm_body(&mut self) -> anyhow::Result<Expr> {
        match self.try_arm()? {
            Some(arm) => Ok(Expr::Lambda(vec![arm])),
            None => self.ascribe(),
        }
    }

    /// `value : Type` — trailing type ascription, the loosest expression form.
    /// `:` means "has type" uniformly. A lone `x : Int` (no value side, e.g. a
    /// record-type field) parses as ascribing the var to its type.
    fn ascribe(&mut self) -> anyhow::Result<Expr> {
        let value = self.compare()?;
        if self.eat(&Tok::Colon) {
            // The type may be a function type (`(Int) -> Int`) — a function that
            // returns a function needs this. `type_ann` parses the arrow; a
            // non-arrow type falls through to the same postfix head `compare`
            // would have produced.
            let ty = self.type_ann()?;
            return Ok(Expr::Ascribe(Box::new(value), Box::new(ty)));
        }
        Ok(value)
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

    /// Application (`f x`, `f(x)`) and projection / reverse-apply (`a.b`); UFCS
    /// (`recv.f(args)` = `f(recv, args)`) is resolved at eval time. Also `?`:
    fn postfix(&mut self) -> anyhow::Result<Expr> {
        let mut expr = self.atom()?;
        loop {
            if self.eat(&Tok::Dot) {
                let rhs = self.atom()?;
                expr = Expr::Dot(Box::new(expr), Box::new(rhs));
            } else if self.starts_atom() {
                // In a condition, a `{` opens the branch block and `is`/`else`
                // are keywords — none are application arguments, so stop.
                let blocks_arg = self.no_block_arg
                    && match self.peek() {
                        Tok::LBrace => true,
                        Tok::Ident(name) => name == "is" || name == "else",
                        _ => false,
                    };
                if blocks_arg {
                    break;
                }
                let arg = thunk_blocks(self.atom()?);
                expr = Expr::Apply(Box::new(expr), Box::new(arg));
            } else {
                break;
            }
        }
        Ok(expr)
    }

    /// `if cond { then }`, `if scrut is Pat { then }`, with optional
    /// `else { els }` or `else if …`. Branches are blocks; the condition is an
    /// expression up to `is` or the opening `{`.
    fn if_expr(&mut self) -> anyhow::Result<Expr> {
        self.pos += 1; // `if`
        let saved = self.no_block_arg;
        self.no_block_arg = true;
        let cond = self.compare()?;
        self.no_block_arg = saved;
        // `is Pattern` — match the scrutinee against a constructor, binding its
        // payload (`if opt is Some(v) { … }`). Reuses the arm-parameter parser.
        let pattern = if matches!(self.peek(), Tok::Ident(name) if name == "is") {
            self.pos += 1;
            Some(Box::new(self.pattern()?))
        } else {
            None
        };
        let then = self.block()?;
        let els = if matches!(self.peek(), Tok::Ident(name) if name == "else") {
            self.pos += 1;
            // `else if …` chains; a bare `else { … }` is the final block.
            if matches!(self.peek(), Tok::Ident(name) if name == "if") {
                Some(Box::new(self.if_expr()?))
            } else {
                Some(Box::new(self.block()?))
            }
        } else {
            None
        };
        Ok(Expr::If {
            cond: Box::new(cond),
            pattern,
            then: Box::new(then),
            els,
        })
    }

    /// An `is`-pattern: a PascalCase constructor, bare (`Some`) or binding its
    /// payload (`Some(v)`). Produces a `Param` mirroring a match arm — `tag` is
    /// the constructor, `bind` the optional payload binder — so the runtime
    /// dispatch path is shared with `.( … )` matches.
    fn pattern(&mut self) -> anyhow::Result<Param> {
        let Tok::Ident(tag) = self.bump() else {
            anyhow::bail!("expected a constructor pattern after `is`");
        };
        anyhow::ensure!(
            tag.chars().next().is_some_and(char::is_uppercase),
            "an `is` pattern must be a PascalCase constructor, found `{tag}`"
        );
        // Optional payload binder: `Some(v)`.
        let bind = if self.eat(&Tok::LParen) {
            let Tok::Ident(name) = self.bump() else {
                anyhow::bail!("expected a binder name in a constructor pattern");
            };
            self.expect(&Tok::RParen)?;
            Some(name)
        } else {
            None
        };
        Ok(Param {
            bind,
            tag: Some(tag),
            lit: None,
            type_hint: false,
            ann: None,
        })
    }

    /// Parse a `{ … }` block as a `Block` expression. Errors if the next token
    /// is not `{` — branches of `if` must be braced.
    fn block(&mut self) -> anyhow::Result<Expr> {
        anyhow::ensure!(
            matches!(self.peek(), Tok::LBrace),
            "expected `{{` to open a block, found {}",
            self.peek()
        );
        self.atom()
    }

    fn starts_atom(&self) -> bool {
        matches!(
            self.peek(),
            Tok::Int(_) | Tok::Str(_) | Tok::Ident(_) | Tok::LParen | Tok::LBrace | Tok::LBracket
        )
    }

    fn atom(&mut self) -> anyhow::Result<Expr> {
        // atom is the recursive entry for every nesting level ((), [], {}), so
        // guarding depth here bounds parser stack growth.
        self.depth += 1;
        anyhow::ensure!(self.depth <= MAX_NESTING, "expression nested too deeply");
        let result = self.atom_inner();
        self.depth -= 1;
        result
    }

    fn atom_inner(&mut self) -> anyhow::Result<Expr> {
        // Control-flow keywords are prefix expression-starters: `if`, `try`,
        // `ret`. They live at atom level so they compose — `(try f(x)) + 5`.
        if let Tok::Ident(name) = self.peek() {
            match name.as_str() {
                "if" => return self.if_expr(),
                "try" => {
                    self.pos += 1;
                    return Ok(Expr::Try(Box::new(self.postfix()?)));
                }
                "ret" => {
                    self.pos += 1;
                    return Ok(Expr::Ret(Box::new(self.bounded()?)));
                }
                _ => {}
            }
        }
        match self.bump() {
            Tok::Int(value) => Ok(Expr::Int(value)),
            Tok::Float(value) => Ok(Expr::Float(value)),
            Tok::Str(value) => Ok(Expr::Str(value)),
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
            other => anyhow::bail!("unexpected {other}"),
        }
    }
}

/// Wrap any `{ }` block in argument position into a nullary lambda `() -> block`
/// — a thunk the callee forces by calling. A function is already a thunk, so a
/// lazy block argument is just an unevaluated function; `if`/`unless` and the
/// like are ordinary functions. Applies to a bare block argument and to a block
/// sitting as a field of a product argument (`if(cond, { body })`); a block in
/// any other position (binding RHS, function body) stays an eager block.
fn thunk_blocks(arg: Expr) -> Expr {
    fn into_thunk(expr: Expr) -> Expr {
        match expr {
            block @ Expr::Block(_) => Expr::Lambda(vec![Arm {
                captures: None,
                params: Vec::new(),
                body: Box::new(block),
            }]),
            other => other,
        }
    }
    match arg {
        Expr::Record(fields) => Expr::Record(
            fields
                .into_iter()
                .map(|field| Field {
                    label: field.label,
                    value: into_thunk(field.value),
                })
                .collect(),
        ),
        other => into_thunk(other),
    }
}
