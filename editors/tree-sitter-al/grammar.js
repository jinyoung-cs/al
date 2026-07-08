// tree-sitter grammar for the "al" programming language.
//
// Tracks src/parser.rs. The goal is faithful highlighting, not a second
// evaluator. A match is not a special form: it is a record of handler lambdas
// (`(ok = v -> …, err = e -> …)`) eliminated by application, so this grammar has
// no match-arm rule — handlers are ordinary record fields whose values are
// lambdas.
//
// Newline handling: `\n` and `;` separate statements at top level and inside
// `{}` blocks, but are insignificant inside `()` and `[]`. Newlines are kept
// OUT of `extras`; `_sep` consumes them between statements, and `_nl` allows
// them between elements inside brackets.
//
// Precedence (loosest → tightest), matching parser.rs:
//   binding `=`  <  `&` (bounds)  <  `:` (ascription)  <  `|>` (pipe)
//   <  `|` (sum)  <  `,` (record)  <  `== < >`  <  `+ -`  <  `* / %`
//   <  `^`  <  unary `-`  <  application & `.`  <  atom

module.exports = grammar({
  name: 'al',

  extras: $ => [/[ \t\r]+/, $.comment],

  word: $ => $.identifier,

  conflicts: $ => [
    [$.field, $.paren_expr],
    [$.record_expr],
    [$.field],
    [$.param, $._atom],
    [$.binding, $._atom],
    [$.capture_group, $.list],
    [$.capture_group, $._atom],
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

    _sep: $ => /[\n;]+/,
    _nl: $ => /[\n\r]+/,

    _statement: $ => choice($.binding, $._top_expr),

    _top_expr: $ => choice(
      $.record_expr,
      $._expr,
    ),

    // `name (: type)? = value` — value may carry a trailing `&` bound clause.
    // Name is snake_case (value) or PascalCase (type / sum declaration).
    binding: $ => seq(
      field('name', choice($.identifier, $.type_identifier)),
      optional(seq(':', field('type', $._type))),
      '=',
      field('value', $.bounded_value),
    ),

    // A binding value with an optional trailing constraint clause
    // `value & a: Ord, b: Show`.
    bounded_value: $ => seq(
      field('value', $._top_expr),
      optional(seq('&', sepBy1(',', $.constraint))),
    ),

    constraint: $ => seq(
      field('var', $.identifier),
      ':',
      field('trait', $.type_identifier),
    ),

    // ──────────────────────────────────────────────────────────────────
    // Expressions
    // ──────────────────────────────────────────────────────────────────

    _expr: $ => choice(
      $.ascribe_expr,
      $.pipe_expr,
      $.sum_type_expr,
      $.binary_expr,
      $.unary_expr,
      $.application,
      $.dot_expr,
      $.if_expr,
      $.ret_expr,
      $.try_expr,
      $.lambda_expr,
      $._atom,
    ),

    // `value : Type` — trailing ascription. Loosest expression form.
    ascribe_expr: $ => prec.left(1, seq(field('value', $._expr), ':', field('type', $._type))),

    // `recv |> f` — reverse application, looser than every value operator.
    pipe_expr: $ => prec.left(2, seq(field('left', $._expr), '|>', field('right', $._expr))),

    sum_type_expr: $ => prec.left(4, seq($._expr, '|', $._expr)),

    binary_expr: $ => choice(
      prec.left(5, seq(field('left', $._expr), field('op', choice('==', '<', '>')), field('right', $._expr))),
      prec.left(6, seq(field('left', $._expr), field('op', choice('+', '-')), field('right', $._expr))),
      prec.left(7, seq(field('left', $._expr), field('op', choice('*', '/', '%')), field('right', $._expr))),
      prec.right(8, seq(field('left', $._expr), field('op', '^'), field('right', $._expr))),
    ),

    unary_expr: $ => prec.right(9, seq('-', field('operand', $._expr))),

    // A `{ }` block is never a *bare* application argument (a lazy-block
    // argument rides inside a record/paren, parsed as a field value). Excluding
    // it here keeps `if cond { then }` from reading the block as an argument of
    // the condition.
    application: $ => prec.left(10, seq(
      field('function', $._expr),
      field('argument', $._arg_atom),
    )),

    _arg_atom: $ => choice(
      $.integer,
      $.string,
      $.unit,
      $.list,
      $.paren_expr,
      $.type_identifier,
      $.identifier,
    ),

    dot_expr: $ => prec.left(10, seq(
      field('object', $._expr),
      '.',
      field('field', $._expr),
    )),

    // `if cond { … }`, `if scrut is variant(binder) { … }`, with `else if` /
    // `else { … }`. The pattern is a lowercase variant, optionally binding payload.
    if_expr: $ => prec.right(2, seq(
      'if',
      field('cond', $._expr),
      optional(seq('is', field('pattern', $.variant_pattern))),
      field('then', $.block),
      optional(seq('else', field('else', choice($.if_expr, $.block)))),
    )),

    // `ret expr` — early return; `try expr` — unwrap / propagate a sum.
    ret_expr: $ => prec.right(2, seq('ret', field('value', $._expr))),
    try_expr: $ => prec.right(2, seq('try', field('value', $._expr))),

    // `some(v)` — a variant pattern binding its payload; bare `none` binds none.
    variant_pattern: $ => seq(
      field('tag', $.identifier),
      optional(seq('(', field('bind', $.identifier), ')')),
    ),

    // A lambda: optional capture group, then a single bound parameter or a
    // parenthesized param list, then `-> body`.
    lambda_expr: $ => prec.right(2, seq(
      optional(field('captures', $.capture_group)),
      field('params', choice($.identifier, $.param_list)),
      '->',
      field('body', $._expr),
    )),

    // `[a, b]` before a lambda — the explicit capture list.
    capture_group: $ => seq('[', optional(sepBy1(',', $.identifier)), ']'),

    param_list: $ => seq(
      '(',
      optional(sepBy1(',', $.param)),
      ')',
    ),

    param: $ => choice(
      seq(field('name', $.identifier), ':', field('type', $._type)),
      field('name', $.identifier),
    ),

    // ──────────────────────────────────────────────────────────────────
    // Type expressions (annotation position)
    // ──────────────────────────────────────────────────────────────────

    _type: $ => choice(
      $.function_type,
      $.type_application,
      $.type_identifier,
      $.identifier,          // a lowercase type variable
      $.record_type,
      $.paren_type,
    ),

    // `(a) -> b` — right associative.
    function_type: $ => prec.right(seq(
      field('param', choice($.type_application, $.type_identifier, $.identifier, $.paren_type)),
      '->',
      field('result', $._type),
    )),

    // `List(a)`, `Map(k, v)`, `Ord(Int)`.
    type_application: $ => prec(1, seq(
      field('constructor', $.type_identifier),
      '(',
      sepBy1(',', $._type),
      ')',
    )),

    // `(x: Int, y: Int)` — a record type (fields are `:`-only).
    record_type: $ => seq(
      '(',
      sepBy1(',', $.type_field),
      ')',
    ),

    type_field: $ => seq(field('label', $.identifier), ':', field('type', $._type)),

    paren_type: $ => seq('(', $._type, ')'),

    // ──────────────────────────────────────────────────────────────────
    // Records — a match is just a record whose field values are lambdas
    // ──────────────────────────────────────────────────────────────────

    record_expr: $ => seq(
      $.field,
      repeat1(seq(repeat($._nl), ',', repeat($._nl), $.field)),
    ),

    // A record field uses `=` (`label = value`); the value may self-ascribe.
    // A lone variable labels itself (field shorthand). A handler field holds a
    // lambda value (`ok = v -> …`) — a match needs no dedicated rule.
    field: $ => choice(
      seq(field('label', $.identifier), '=', field('value', $._expr)),
      field('value', $._expr),
    ),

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

    paren_expr: $ => seq(
      '(',
      repeat($._nl),
      choice($.record_expr, $._expr),
      repeat($._nl),
      ')',
    ),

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
    comment: $ => /\/\/[^\n]*/,
  },
});

// `a, b, c` — one or more `rule` separated by `sep`.
function sepBy1(sep, rule) {
  return seq(rule, repeat(seq(sep, rule)));
}
