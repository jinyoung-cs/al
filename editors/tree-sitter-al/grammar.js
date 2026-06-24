// tree-sitter grammar for the "al" programming language.
//
// Newline handling: `\n` and `;` act as statement separators at top level
// and inside `{}` blocks, but are insignificant inside `()` and `[]`.
//
// We model this without an external scanner by keeping newlines OUT of extras
// at the grammar level, and explicitly consuming them only where needed.
// Inside `()` and `[]` the grammar allows optional `_nl` (newline sequences)
// between elements.
//
// Precedence levels (loosest → tightest), matching parser.rs:
//   1  binding `=`
//   2  lambda `->` (right-assoc)
//   3  `|` (sum, left-assoc)
//   4  `== < >` (comparison, left-assoc)
//   5  `+ -` (additive, left-assoc)
//   6  `* / %` (multiplicative, left-assoc)
//   7  `^` (exponentiation, right-assoc)
//   8  application & `.` (left-assoc, highest non-atom)

module.exports = grammar({
  name: 'al',

  // Only spaces/tabs are always-extras. Newlines are explicit in the grammar.
  // Comments include their trailing newline so they act as statement
  // separators when they appear between statements.
  // Spaces/tabs are always insignificant. Comments are extras so they appear
  // as named nodes in the parse tree (needed for highlighting), and can appear
  // anywhere between tokens. The `_sep` rule handles statement separation.
  extras: $ => [/[ \t\r]+/, $.comment],

  word: $ => $.identifier,

  conflicts: $ => [
    [$.binding, $._expr],
    [$.typed_pattern, $.field],
    [$.typed_pattern, $.tag_pattern],
    [$.match_arm, $.lambda_expr],
    [$.application, $.dot_expr],
    // `(expr \n` — could be paren_expr or record_expr/match_arms_expr with newline before comma
    [$.field, $.paren_expr],
    [$.match_arm, $.paren_expr],
    [$.match_arms_expr],
    [$.record_expr],
    // `TypeIdent =` — PascalCase binding vs expression
    [$.binding, $.sum_type_expr],
    // `(a, b) ->` param list vs `(expr)` / record / match-arms
    [$.param_list, $.paren_expr],
    [$.param_list, $.paren_expr, $.match_arms_expr],
    [$.param_list, $.record_expr],
    [$.tag_pattern, $._atom],
    [$.bind_pattern, $._atom],
    [$.typed_pattern, $.field],
    [$.param_list, $.unit],
    [$.typed_pattern, $._atom],
    [$.typed_pattern, $.field, $._atom],
    [$.literal_pattern, $._atom],
  ],

  rules: {
    source_file: $ => seq(
      repeat($._sep),
      optional(seq(
        $._statement,
        repeat(seq(repeat1($._sep), $._statement)),
        repeat($._sep),
      )),
    ),

    // Statement separator: newlines and semicolons.
    // Comments are extras and appear between tokens transparently.
    // A comment's trailing newline IS a separator; since the comment regex
    // does NOT consume the `\n`, the `\n` remains and will match `_sep`.
    _sep: $ => /[\n;]+/,

    // Optional newlines inside ()/([] — allows multi-line expressions there
    _nl: $ => /[\n\r]+/,

    _statement: $ => choice(
      $.binding,
      $._top_expr,
    ),

    _top_expr: $ => choice(
      $.record_expr,
      $.match_arms_expr,
      $._expr,
    ),

    // `name (: TypeIdent)? = top_expr`
    // Name can be snake_case (value binding) or PascalCase (type/sum declaration).
    binding: $ => seq(
      field('name', choice($.identifier, $.type_identifier)),
      optional(seq(':', field('type', $.type_identifier))),
      '=',
      field('value', $._top_expr),
    ),

    // ──────────────────────────────────────────────────────────────────
    // Expressions
    // ──────────────────────────────────────────────────────────────────

    _expr: $ => choice(
      $.sum_type_expr,
      $.binary_expr,
      $.unary_expr,
      $.application,
      $.dot_expr,
      $.try_expr,
      $.lambda_expr,
      $._atom,
    ),

    sum_type_expr: $ => prec.left(3, seq($._expr, '|', $._expr)),

    binary_expr: $ => choice(
      prec.left(4, seq(field('left', $._expr), field('op', choice('==', '<', '>')), field('right', $._expr))),
      prec.left(5, seq(field('left', $._expr), field('op', choice('+', '-')), field('right', $._expr))),
      prec.left(6, seq(field('left', $._expr), field('op', choice('*', '/', '%')), field('right', $._expr))),
      prec.right(7, seq(field('left', $._expr), field('op', '^'), field('right', $._expr))),
    ),

    unary_expr: $ => prec.right(8, seq('-', field('operand', $._expr))),

    application: $ => prec.left(9, seq(
      field('function', $._expr),
      field('argument', $._atom),
    )),

    dot_expr: $ => prec.left(9, seq(
      field('object', $._expr),
      '.',
      field('field', $._expr),
    )),

    // `expr?` — try/propagate postfix.
    // `expr?` (try / propagate) or `cond ? value` (value-carrying guard).
    try_expr: $ => prec.left(9, seq(
      field('subject', $._expr),
      '?',
      optional(field('value', $._atom)),
    )),

    lambda_expr: $ => prec.right(2, seq(
      field('pattern', choice($._pattern, $.param_list)),
      '->',
      field('body', $._expr),
    )),

    // `(a, b: T)` / `()` — a parenthesized product-destructuring parameter list.
    param_list: $ => prec.dynamic(1, seq(
      '(',
      optional(seq($._pattern, repeat(seq(',', $._pattern)))),
      ')',
    )),

    // ──────────────────────────────────────────────────────────────────
    // Comma lists
    // ──────────────────────────────────────────────────────────────────

    match_arms_expr: $ => seq(
      $.match_arm,
      repeat1(seq(repeat($._nl), ',', repeat($._nl), $.match_arm)),
    ),

    match_arm: $ => seq(
      field('pattern', $._pattern),
      '->',
      field('body', $._expr),
    ),

    record_expr: $ => seq(
      $.field,
      repeat1(seq(repeat($._nl), ',', repeat($._nl), $.field)),
    ),

    field: $ => choice(
      seq(field('label', $.identifier), ':', field('value', $._expr)),
      field('value', $._expr),
    ),

    // ──────────────────────────────────────────────────────────────────
    // Patterns
    // ──────────────────────────────────────────────────────────────────

    _pattern: $ => choice(
      $.typed_pattern,
      $.tag_pattern,
      $.literal_pattern,
      $.bind_pattern,
    ),

    typed_pattern: $ => seq(
      field('name', $.identifier),
      ':',
      field('type', $.type_identifier),
    ),

    tag_pattern: $ => $.type_identifier,

    // `"+" -> ...`, `0 -> ...` — match a literal value (a singleton member).
    literal_pattern: $ => choice($.integer, $.string),

    // an ordinary binder, or `_` the wildcard.
    bind_pattern: $ => $.identifier,

    // ──────────────────────────────────────────────────────────────────
    // Atoms
    // ──────────────────────────────────────────────────────────────────

    _atom: $ => choice(
      $.integer,
      $.string,
      $.unit,
      $.list,
      $.block,
      $.paren_expr,
      $.type_identifier,
      $.identifier,
    ),

    unit: $ => seq('(', ')'),

    // Inside parens: optional newlines between elements
    paren_expr: $ => seq(
      '(',
      repeat($._nl),
      choice(
        $.match_arms_expr,
        $.record_expr,
        $._expr,
      ),
      repeat($._nl),
      ')',
    ),

    // match_arms_expr and record_expr inside parens need to allow newlines
    // between their comma-separated elements. We handle this by adding
    // paren-specific versions.
    //
    // Actually, since match_arms_expr uses ',' directly without $._nl,
    // we need to handle newlines around commas inside parens.
    // Simplest: allow $._nl as extras within paren/list context by making
    // the comma separator in match_arms/record optionally include newlines.
    // But tree-sitter doesn't support context-sensitive extras.
    //
    // Alternative: make match_arms_expr and record_expr allow optional
    // newlines around commas.

    block: $ => seq(
      '{',
      repeat($._sep),
      optional(seq(
        $._statement,
        repeat(seq(repeat1($._sep), $._statement)),
        repeat($._sep),
      )),
      '}',
    ),

    list: $ => seq(
      '[',
      repeat($._nl),
      optional(seq(
        $._expr,
        repeat(seq(repeat($._nl), ',', repeat($._nl), $._expr)),
        repeat($._nl),
      )),
      ']',
    ),

    integer: $ => /[0-9]+/,

    string: $ => /"[^"]*"/,

    type_identifier: $ => /[A-Z][A-Za-z0-9_]*/,

    identifier: $ => /[a-z_][A-Za-z0-9_]*/,

    // comment: a //-line; does NOT include trailing \n here since _sep handles it
    comment: $ => /\/\/[^\n]*/,
  },
});
