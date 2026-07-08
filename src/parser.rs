//! Recursive-descent parser. Precedence, loosest → tightest:
//! binding `=`  <  trait bound `&`  <  `:` (ascription)  <  `|>` (pipe)
//! <  `,` (record / fields)  <  `== < >`  <  `+ -`  <  `* /`  <  `^`
//! <  application & `.`  <  atom.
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

/// Precompute, for each `(` index, the index of its matching `)` — so lambda-head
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
            // `=` is uniform: evaluate the RHS regardless of the binder's case.
            // Sum-ness lives in the RHS (`a | b`), never in the LHS case — a
            // one-variant sum has no `|`, so there is no one-variant literal until
            // types-are-values lands. See DECISIONS.md D2.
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

    /// One constraint `Var: Trait` — a type variable bounded by a trait
    /// (dictionary) name; both are PascalCase.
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

    /// `ok: t | err: e` — sum former, looser than `,`. Each variant is a
    /// lowercase tag with an optional `: payloadType` (bare `true` has none). A
    /// lone term with no `|` passes through unwrapped (not a sum).
    fn sum(&mut self) -> anyhow::Result<Expr> {
        let first = self.comma()?;
        if !matches!(self.peek(), Tok::Pipe) {
            return Ok(first);
        }
        let mut variants = vec![require_variant(first)?];
        while self.eat(&Tok::Pipe) {
            let term = self.comma()?;
            variants.push(require_variant(term)?);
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

    /// `,`-separated fields → a record (or the bare value when there is a single
    /// unlabeled field). A field is `label = value`, a lambda, or a bare value;
    /// a match is just a record whose field values happen to be handler lambdas
    /// (`(ok = v -> …, err = e -> …)`), so it needs no special form.
    fn comma(&mut self) -> anyhow::Result<Expr> {
        let mut fields = vec![self.field()?];
        while self.eat(&Tok::Comma) {
            fields.push(self.field()?);
        }
        // A single unlabeled field is just its value (parenthesized expression).
        if let [Field { label: None, .. }] = fields.as_slice() {
            return Ok(fields.into_iter().next().unwrap().value);
        }
        // Field shorthand: in a multi-field record, a lone variable `foo` labels
        // itself — `foo` becomes `foo = foo`.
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

    /// One comma-field: a labeled field `label = value`, or a bare value. The
    /// value may be a lambda (`v -> body`, `(a, b) -> body`), so a record of
    /// lambdas — a match — needs no special handling here.
    fn field(&mut self) -> anyhow::Result<Field> {
        // A labeled field uses `=`: `label = value` (the value may carry its own
        // `: Type` ascription, e.g. `x = 5: Int`). Labels are lowercase; a
        // PascalCase `Name = ...` is not a field (it reads as a type in
        // annotation position, not a record member).
        if let Tok::Ident(name) = self.peek().clone()
            && name
                .chars()
                .next()
                .is_some_and(|c| c.is_lowercase() || c == '_')
            && matches!(self.toks.get(self.pos + 1), Some(Tok::Eq))
        {
            self.pos += 2;
            return Ok(Field {
                label: Some(name),
                value: self.field_value()?,
            });
        }
        Ok(Field {
            label: None,
            value: self.field_value()?,
        })
    }

    /// A lambda, if the lookahead is one (else `None`, consuming nothing):
    ///   `n -> body`              single bound parameter
    ///   `(a, b: T, ...) -> body` parenthesized parameter list
    ///   `[caps](...) -> body`    with an explicit capture group
    fn try_lambda(&mut self) -> anyhow::Result<Option<Expr>> {
        // Explicit capture group `[a, b]` before the params, only when its
        // matching `]` is followed by a lambda head — a bare list `[1, 2]` never
        // is, so there is no clash.
        let captures = if matches!(self.peek(), Tok::LBracket) && self.capture_group_ahead() {
            Some(self.capture_group()?)
        } else {
            None
        };
        let mut arm = match self.try_arm_inner()? {
            Some(arm) => arm,
            None if captures.is_some() => {
                anyhow::bail!("expected a lambda after a capture group `[...]`")
            }
            None => return Ok(None),
        };
        arm.captures = captures;
        Ok(Some(Expr::Lambda(arm)))
    }

    /// Whether a `[` at the cursor opens a capture group (vs. a list literal):
    /// true when the matching `]` is followed by a lambda head — `(` or an
    /// `ident ->` single-param form.
    fn capture_group_ahead(&self) -> bool {
        let Some(close) = self.matching_bracket(self.pos) else {
            return false;
        };
        match self.toks.get(close + 1) {
            Some(Tok::LParen) => true,
            Some(Tok::Ident(_)) => matches!(self.toks.get(close + 2), Some(Tok::Arrow)),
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

    /// Index of the `]` matching the `[` at `open`, by a local `[`/`]` depth
    /// scan (parens/braces are not balanced here — capture groups admit only
    /// idents and commas, so they never appear).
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
        // Parenthesized parameter list: `(params) -> body`.
        if matches!(self.peek(), Tok::LParen)
            && let Some(end) = self.matching_paren(self.pos)
            && matches!(self.toks.get(end + 1), Some(Tok::Arrow))
        {
            self.pos += 1; // (
            let mut params = Vec::new();
            if !matches!(self.peek(), Tok::RParen) {
                params.push(self.param()?);
                while self.eat(&Tok::Comma) {
                    params.push(self.param()?);
                }
            }
            self.expect(&Tok::RParen)?;
            self.expect(&Tok::Arrow)?;
            let body = self.field_value()?;
            return Ok(Some(Arm {
                captures: None,
                params,
                body: Box::new(body),
            }));
        }
        // Single bare parameter: `n -> body`.
        if matches!(self.peek(), Tok::Ident(_))
            && matches!(self.toks.get(self.pos + 1), Some(Tok::Arrow))
        {
            let param = self.param()?;
            self.expect(&Tok::Arrow)?;
            let body = self.field_value()?;
            return Ok(Some(Arm {
                captures: None,
                params: vec![param],
                body: Box::new(body),
            }));
        }
        Ok(None)
    }

    /// One parameter: `name` or `name: Type`. The annotation (when present) is a
    /// type expression the checker reads; the runtime ignores it.
    fn param(&mut self) -> anyhow::Result<Param> {
        let Tok::Ident(name) = self.bump() else {
            anyhow::bail!("expected parameter name");
        };
        let ann = if self.eat(&Tok::Colon) {
            Some(Box::new(self.type_ann()?))
        } else {
            None
        };
        Ok(Param { bind: name, ann })
    }

    /// A type annotation: an applied/atomic type (`Int`, `List(a)`) optionally
    /// followed by `-> result`, making a function type. The arrow is right
    /// associative (`(a) -> (b) -> c`). Encoded as a single-param `Lambda` so the
    /// checker reads it as `Type::Fn`; the parameter type rides in the param.
    fn type_ann(&mut self) -> anyhow::Result<Expr> {
        let head = self.postfix()?;
        if !self.eat(&Tok::Arrow) {
            return Ok(head);
        }
        let result = self.type_ann()?;
        let param = Param {
            bind: "_".to_string(),
            ann: Some(Box::new(head)),
        };
        Ok(Expr::Lambda(Arm {
            captures: None,
            params: vec![param],
            body: Box::new(result),
        }))
    }

    /// Index of the `)` matching the `(` at `open` — O(1) via the precomputed
    /// table.
    fn matching_paren(&self, open: usize) -> Option<usize> {
        self.close_of.get(open).copied().flatten()
    }

    /// A field value: a lambda (`v -> body`, `(a, b) -> body`, `[caps](…) ->`) or
    /// an expression. Never consumes a top-level `,` (that separates fields).
    fn field_value(&mut self) -> anyhow::Result<Expr> {
        match self.try_lambda()? {
            Some(lambda) => Ok(lambda),
            None => self.ascribe(),
        }
    }

    /// `value : Type` — trailing type ascription, the loosest expression form.
    /// `:` means "has type" uniformly. A lone `x : Int` (no value side, e.g. a
    /// record-type field) parses as ascribing the var to its type.
    fn ascribe(&mut self) -> anyhow::Result<Expr> {
        let value = self.pipe()?;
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

    /// `recv |> f(args)` — the pipe: reverse application, `f(recv, args)` (recv
    /// prepended as the first argument). Left-associative and looser than every
    /// value operator, so a whole expression pipes as one argument (`a + b |> f`
    /// is `f(a + b)`); a bare `recv |> f` is `f(recv)`. Desugars to a plain
    /// forward `Apply` — it is *not* `.` (elimination reads a value's own
    /// structure; the pipe feeds it outward), so it shares no machinery with it.
    fn pipe(&mut self) -> anyhow::Result<Expr> {
        let mut lhs = self.compare()?;
        while self.eat(&Tok::PipeGt) {
            lhs = match self.compare()? {
                // `recv |> f(args)` → `f(recv, args)`: prepend recv into the call.
                Expr::Apply(callee, arg) => {
                    let args = match *arg {
                        Expr::Record(mut fields) => {
                            fields.insert(
                                0,
                                Field {
                                    label: None,
                                    value: lhs,
                                },
                            );
                            Expr::Record(fields)
                        }
                        other => Expr::Record(vec![
                            Field {
                                label: None,
                                value: lhs,
                            },
                            Field {
                                label: None,
                                value: other,
                            },
                        ]),
                    };
                    Expr::Apply(callee, Box::new(args))
                }
                // `recv |> f` → `f(recv)`.
                bare => Expr::Apply(Box::new(bare), Box::new(lhs)),
            };
        }
        Ok(lhs)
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
    /// (`recv.f(args)` = `f(recv, args)`) is resolved at eval time.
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
        let cond = self.pipe()?;
        self.no_block_arg = saved;
        // `is pattern` — a variant tag with an optional payload binder.
        let pattern = if matches!(self.peek(), Tok::Ident(name) if name == "is") {
            self.pos += 1;
            Some(self.pattern()?)
        } else {
            None
        };
        let then = self.block()?;
        let els = if matches!(self.peek(), Tok::Ident(name) if name == "else") {
            self.pos += 1;
            // `else if …` chains; a bare `else { … }` is the final block.
            if matches!(self.peek(), Tok::Ident(name) if name == "if") {
                Some(self.if_expr()?)
            } else {
                Some(self.block()?)
            }
        } else {
            None
        };
        // `if` is sugar for total elimination `.()`. Desugar at parse time so the
        // runtime and checker have one control construct (match), not two:
        //   if c { t } else { e }        →  c.(true = _ -> t, false = _ -> e)
        //   if c { t }                   →  c.(true = _ -> t, false = _ -> ())
        //   if x is v(p) { t } else { e } →  x.(v = p -> t, _ = _ -> e)
        // A missing else is Unit; an `is`-binder becomes the matched arm's param.
        let els = els.unwrap_or(Expr::Unit);
        let handlers = match pattern {
            Some(pat) => {
                let binder = pat.bind.unwrap_or_else(|| "_".to_string());
                vec![
                    handler_arm(&pat.tag, &binder, then),
                    handler_arm("_", "_", els),
                ]
            }
            None => vec![
                handler_arm("true", "_", then),
                handler_arm("false", "_", els),
            ],
        };
        Ok(Expr::Dot(Box::new(cond), Box::new(Expr::Record(handlers))))
    }

    /// An `is`-pattern: a variant tag, bare (`none`) or binding its payload
    /// (`some(v)`). Matches the scrutinee's variant and binds the payload.
    fn pattern(&mut self) -> anyhow::Result<crate::ast::Pattern> {
        let Tok::Ident(tag) = self.bump() else {
            anyhow::bail!("expected a variant pattern after `is`");
        };
        // Optional payload binder: `some(v)`.
        let bind = if self.eat(&Tok::LParen) {
            let Tok::Ident(name) = self.bump() else {
                anyhow::bail!("expected a binder name in a variant pattern");
            };
            self.expect(&Tok::RParen)?;
            Some(name)
        } else {
            None
        };
        Ok(crate::ast::Pattern { tag, bind })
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
        // Control-flow keywords are prefix expression-starters: `if`, `try`.
        // They live at atom level so they compose — `(try f(x)) + 5`.
        if let Tok::Ident(name) = self.peek() {
            match name.as_str() {
                "if" => return self.if_expr(),
                "try" => {
                    self.pos += 1;
                    return Ok(Expr::Try(Box::new(self.postfix()?)));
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
            block @ Expr::Block(_) => Expr::Lambda(Arm {
                captures: None,
                params: Vec::new(),
                body: Box::new(block),
            }),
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

/// One arm of a desugared `if` match: `tag = binder -> body`, i.e. a record
/// field labeled `tag` whose value is a single-parameter lambda binding `binder`.
fn handler_arm(tag: &str, binder: &str, body: Expr) -> Field {
    Field {
        label: Some(tag.to_string()),
        value: Expr::Lambda(crate::ast::Arm {
            captures: None,
            params: vec![crate::ast::Param {
                bind: binder.to_string(),
                ann: None,
            }],
            body: Box::new(body),
        }),
    }
}

/// Interpret a parsed term as a sum variant: a bare tag `true` (payload `None`),
/// or an ascription `ok: t` (tag `ok`, payload `t`). Returns the term back as
/// `Err` when it is neither shape, so a caller can fall through.
fn variant_of(term: Expr) -> Result<crate::ast::Variant, Expr> {
    match term {
        Expr::Var(tag) => Ok(crate::ast::Variant { tag, payload: None }),
        Expr::Ascribe(label, payload) if matches!(label.as_ref(), Expr::Var(_)) => {
            let Expr::Var(tag) = *label else {
                unreachable!()
            };
            Ok(crate::ast::Variant {
                tag,
                payload: Some(payload),
            })
        }
        other => Err(other),
    }
}

/// A variant in a `|`-sum position, where a non-variant term is an error.
fn require_variant(term: Expr) -> anyhow::Result<crate::ast::Variant> {
    variant_of(term).map_err(|term| {
        anyhow::anyhow!("sum variant must be `tag` or `tag: payloadType`, found {term:?}")
    })
}
