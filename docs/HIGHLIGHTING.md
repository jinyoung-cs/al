# Syntax Highlighting & Editor Support for al

## 1. Landscape

Four main approaches, ordered by implementation cost and architectural layer:

| Approach | Effort | Editor reach | Accuracy |
|---|---|---|---|
| TextMate grammar (`.tmLanguage.json`) | Low | VS Code, Sublime, GitHub (via Linguist), Zed | Regex-bounded; no parse tree |
| tree-sitter grammar (`grammar.js` + `highlights.scm`) | Medium | Neovim, Helix, Zed, GitHub code view, Atom | Full parse tree; incremental |
| Vim/Emacs traditional files | Low–Medium | Vim/Neovim (legacy), Emacs | Regex or SMIE; editor-specific |
| LSP semantic tokens | High | Any LSP client | Exact — uses the real parser |

### How they differ

**TextMate grammar** is a stack of regex rules with scope names. VS Code and
Sublime consume it directly. GitHub Linguist uses it for `.al` detection and
coloring on github.com. Fast to write, limited in expressiveness — no
context, no parse tree, patterns fire independently on each line. Enough for
a small regular-ish language like al where the interesting distinctions
(PascalCase → type name, snake_case → value/constructor) are detectable by
regex.

**tree-sitter** is a separate parser (written in `grammar.js`, compiled to C)
that produces a concrete syntax tree incrementally. The `highlights.scm` file
maps tree nodes to capture names (`@type`, `@variable`, etc.). Neovim ≥0.5
uses tree-sitter natively; Helix and Zed are tree-sitter-first. GitHub's new
code view uses tree-sitter for navigation and search. The critical cost:
tree-sitter is its own parser, completely independent of the Rust interpreter.
Every grammar change in `lexer.rs`/`parser.rs` must be manually mirrored in
`grammar.js`. For a language still evolving, this maintenance burden is real.

**Vim/Neovim regex syntax** (`syntax/al.vim`) is the traditional fallback.
Neovim users who don't have a tree-sitter grammar will use this. ~50 lines,
no dependency chain.

**LSP semantic tokens** are emitted by a language server over the LSP protocol.
The server uses the *real* al parser — no duplication, perfect accuracy. Every
editor that speaks LSP (VS Code, Neovim + nvim-lspconfig, Helix, Zed) gets
the tokens. High upfront cost (requires a functioning language server), but
the only approach that stays correct as the language evolves without manual
sync.

### Recommendation: order of implementation

1. **TextMate grammar + VS Code extension** — one afternoon, instant payoff
   in the editor you're most likely using now.
2. **Vim syntax file** — 30 minutes, covers Neovim users without tree-sitter.
3. **tree-sitter grammar** — once the grammar is stable (post-type-checker),
   submit to `nvim-treesitter` and eventually Linguist.
4. **LSP semantic tokens** — once a language server exists. This supersedes
   the above for any LSP client.

---

## 2. TextMate Grammar

File: `editors/vscode/syntaxes/al.tmLanguage.json`

The key al-specific pattern: any identifier starting with an uppercase letter
is a type or sum-type name (`entity.name.type.al`); any starting with lowercase
or `_` is a value, variable, or constructor (`variable.other.al`). PascalCase
is reserved for types; variant constructors (`ok`, `err`, `some`, `none`,
`true`, `false`) are lowercase values.

The full grammar skeleton:

```json
{
  "$schema": "https://raw.githubusercontent.com/martinring/tmlanguage/master/tmlanguage.json",
  "name": "al",
  "scopeName": "source.al",
  "fileTypes": ["al"],
  "patterns": [
    { "include": "#comment" },
    { "include": "#string" },
    { "include": "#number" },
    { "include": "#keyword" },
    { "include": "#operator" },
    { "include": "#type_ident" },
    { "include": "#variable" }
  ],
  "repository": {
    "comment": {
      "name": "comment.line.double-slash.al",
      "match": "//.*$"
    },
    "string": {
      "name": "string.quoted.double.al",
      "begin": "\"",
      "end": "\"",
      "patterns": []
    },
    "number": {
      "name": "constant.numeric.integer.al",
      "match": "\\b[0-9]+\\b"
    },
    "keyword": {
      "name": "keyword.control.al",
      "match": "\\b(pub|prv|async|const|if|else|is|ret|try)\\b"
    },
    "operator": {
      "patterns": [
        {
          "name": "keyword.operator.arrow.al",
          "match": "->"
        },
        {
          "name": "keyword.operator.comparison.al",
          "match": "==|<|>"
        },
        {
          "name": "keyword.operator.assignment.al",
          "match": "(?<![=!<>])=(?!=)"
        },
        {
          "name": "keyword.operator.arithmetic.al",
          "match": "[+\\-*/%^]"
        },
        {
          "name": "keyword.operator.type.al",
          "match": "[|,]"
        },
        {
          "name": "keyword.operator.annotation.al",
          "match": ":"
        },
        {
          "name": "keyword.operator.pipe.al",
          "match": "\\."
        }
      ]
    },
    "type_ident": {
      "comment": "PascalCase identifier — type or sum-type name.",
      "name": "entity.name.type.al",
      "match": "\\b[A-Z][A-Za-z0-9_]*\\b"
    },
    "variable": {
      "comment": "snake_case identifier — value, binder, or variant constructor.",
      "name": "variable.other.al",
      "match": "\\b[a-z_][A-Za-z0-9_]*\\b"
    }
  }
}
```

### Scope name rationale

| Scope | Token |
|---|---|
| `comment.line.double-slash.al` | `// ...` |
| `string.quoted.double.al` | `"..."` |
| `constant.numeric.integer.al` | `0`–`9` runs |
| `keyword.control.al` | `if else is ret try pub prv async const` |
| `keyword.operator.arrow.al` | `->` (lambda separator) |
| `keyword.operator.comparison.al` | `== < >` |
| `keyword.operator.assignment.al` | `=` (binding + record field) |
| `keyword.operator.arithmetic.al` | `+ - * / % ^` |
| `keyword.operator.type.al` | `\|` (sum former), `,` (product former) |
| `keyword.operator.annotation.al` | `:` (type annotation + record field) |
| `keyword.operator.pipe.al` | `.` (projection + reverse-apply) |
| `entity.name.type.al` | `[A-Z][A-Za-z0-9_]*` |
| `variable.other.al` | `[a-z_][A-Za-z0-9_]*` |

Note: `:` and `.` are deliberately not split into separate scopes for
annotation vs. record-field and projection vs. pipe — doing so correctly
requires parse context that a TextMate regex cannot determine. Themes will
color them uniformly, which is acceptable.

The `=` pattern uses a negative lookbehind/lookahead to avoid matching `==`.
The `-` in `keyword.operator.arithmetic.al` must come after the `->` rule
since TextMate tries patterns in `patterns` array order.

---

## 3. tree-sitter Grammar

tree-sitter is a separate parser. `grammar.js` must encode al's full
grammar independently of `parser.rs`. This is the primary maintenance cost.

### `grammar.js` skeleton

The precedence levels match `parser.rs`:
`binding =` < `&` (bounds) < `:` (ascription) < `|` (sum) < `,` (record)
< `== < >` < `+ -` < `* / %` < `^` < unary `-` < application & `.` < atom

tree-sitter uses numeric precedences; higher = tighter binding.

```js
// editors/tree-sitter-al/grammar.js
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

    // `name (: type)? = value`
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

    _expr: $ => choice(
      $.ascribe_expr,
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

    // `value : Type` — trailing ascription.
    ascribe_expr: $ => prec.left(1, seq(
      field('value', $._expr), ':', field('type', $._type),
    )),

    sum_type_expr: $ => prec.left(4, seq($._expr, '|', $._expr)),

    binary_expr: $ => choice(
      prec.left(5, seq(field('left', $._expr), field('op', choice('==', '<', '>')), field('right', $._expr))),
      prec.left(6, seq(field('left', $._expr), field('op', choice('+', '-')), field('right', $._expr))),
      prec.left(7, seq(field('left', $._expr), field('op', choice('*', '/', '%')), field('right', $._expr))),
      prec.right(8, seq(field('left', $._expr), field('op', '^'), field('right', $._expr))),
    ),

    unary_expr: $ => prec.right(9, seq('-', field('operand', $._expr))),

    // `f x` — juxtaposition. Block args are excluded to keep `if cond { }` unambiguous.
    application: $ => prec.left(10, seq(
      field('function', $._expr),
      field('argument', $._arg_atom),
    )),

    _arg_atom: $ => choice(
      $.integer, $.string, $.unit, $.list, $.paren_expr,
      $.type_identifier, $.identifier,
    ),

    dot_expr: $ => prec.left(10, seq(
      field('object', $._expr), '.', field('field', $._expr),
    )),

    // `if cond { … }`, `if scrut is variant(binder) { … }`, with `else if` /
    // `else { … }`.
    if_expr: $ => prec.right(2, seq(
      'if',
      field('cond', $._expr),
      optional(seq('is', field('pattern', $.variant_pattern))),
      field('then', $.block),
      optional(seq('else', field('else', choice($.if_expr, $.block)))),
    )),

    ret_expr: $ => prec.right(2, seq('ret', field('value', $._expr))),
    try_expr: $ => prec.right(2, seq('try', field('value', $._expr))),

    // `some(v)` — variant with payload binding; bare `none` binds nothing.
    // The tag is a lowercase identifier (variant labels are values).
    variant_pattern: $ => seq(
      field('tag', $.identifier),
      optional(seq('(', field('bind', $.identifier), ')')),
    ),

    // A lambda: optional capture group, then a single bound name or a
    // parenthesized param list, then `-> body`.
    // There is no pattern dispatch in a lambda — dispatch is application of
    // a record of handler lambdas to a sum value (see docs/SUMS.md).
    lambda_expr: $ => prec.right(2, seq(
      optional(field('captures', $.capture_group)),
      field('params', choice($.identifier, $.param_list)),
      '->',
      field('body', $._expr),
    )),

    capture_group: $ => seq('[', optional(sepBy1(',', $.identifier)), ']'),

    param_list: $ => seq('(', optional(sepBy1(',', $.param)), ')'),

    param: $ => choice(
      seq(field('name', $.identifier), ':', field('type', $._type)),
      field('name', $.identifier),
    ),

    _type: $ => choice(
      $.function_type, $.type_application, $.type_identifier,
      $.identifier, $.record_type, $.paren_type,
    ),

    function_type: $ => prec.right(seq(
      field('param', choice($.type_application, $.type_identifier, $.identifier, $.paren_type)),
      '->',
      field('result', $._type),
    )),

    type_application: $ => prec(1, seq(
      field('constructor', $.type_identifier),
      '(',
      sepBy1(',', $._type),
      ')',
    )),

    record_type: $ => seq('(', sepBy1(',', $.type_field), ')'),

    type_field: $ => seq(field('label', $.identifier), ':', field('type', $._type)),

    paren_type: $ => seq('(', $._type, ')'),

    // A match is a record whose fields are handler lambdas — no dedicated rule.
    // `(ok = v -> …, err = e -> …)` is a plain record_expr.
    record_expr: $ => seq(
      $.field,
      repeat1(seq(repeat($._nl), ',', repeat($._nl), $.field)),
    ),

    field: $ => choice(
      seq(field('label', $.identifier), '=', field('value', $._expr)),
      field('value', $._expr),
    ),

    _atom: $ => choice(
      $.integer, $.string, $.unit, $.list, $.block,
      $.paren_expr, $.type_identifier, $.identifier,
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
    // PascalCase: type names and sum-type names only.
    type_identifier: $ => /[A-Z][A-Za-z0-9_]*/,
    // snake_case: values, binders, and variant constructors.
    identifier: $ => /[a-z_][A-Za-z0-9_]*/,
    comment: $ => /\/\/[^\n]*/,
  },
});

function sepBy1(sep, rule) {
  return seq(rule, repeat(seq(sep, rule)));
}
```

### `highlights.scm`

```scheme
; editors/tree-sitter-al/queries/highlights.scm

(comment) @comment
(string) @string
(integer) @number
(unit) @constant.builtin

; PascalCase: types and sum-type names (constructors are lowercase values)
(type_identifier) @type

; ── identifier roles (catch-all first; specific roles override) ──────
(identifier) @variable
(binding name: (identifier) @variable)
; function and type parameters
(param name: (identifier) @variable.parameter)
(lambda_expr params: (identifier) @variable.parameter)
; record fields and trait-dictionary entries are properties
(field label: (identifier) @property)
(type_field label: (identifier) @property)
; a lowercase type variable in a constraint reads as a parameter
(constraint var: (identifier) @variable.parameter)
; a call head `foo(...)` reads as a function
(application function: (identifier) @function)
; the constructor of an applied type, `List` in `List(a)`
(type_application constructor: (type_identifier) @type)

; ── operators ────────────────────────────────────────────────────────
["+" "-" "*" "/" "%" "^" "==" "<" ">"] @operator
; type algebra
["->" "|" ":" "&"] @keyword
[","] @punctuation.delimiter
["=" "."] @operator

; ── bracket families ─────────────────────────────────────────────────
["(" ")"] @operator
["[" "]"] @type
["{" "}"] @function

; ── control-flow keywords ────────────────────────────────────────────
["if" "else" "is" "ret" "try"] @keyword.control
; the variant tag and payload binder in `if x is some(v)`
(variant_pattern tag: (identifier) @constructor)
(variant_pattern bind: (identifier) @variable.parameter)

; reserved keywords (lex as identifiers until implemented)
((identifier) @keyword
  (#match? @keyword "^(pub|prv|async|const)$"))
```

### Key grammar nodes

| Node | What it covers |
|---|---|
| `binding` | `name (: type)? = value` — top-level and block bindings |
| `lambda_expr` | `[captures] params -> body`; `params` is `identifier` or `param_list` |
| `variant_pattern` | `tag` (identifier) + optional `(bind)` — used in `if x is tag(v)` |
| `record_expr` | Comma-separated `field`s; a match is a `record_expr` whose values are `lambda_expr`s |
| `if_expr` | `if cond [is variant_pattern] { … } [else …]` |
| `type_identifier` | PascalCase — types and sum-type names only |
| `identifier` | snake_case — values, binders, and variant constructors |

There is no `match_arm` or `match_arms_expr` node. A match is structural:
a `record_expr` eliminated by `.` (dot_expr / application).

### Maintenance cost

Every change to `lexer.rs` or `parser.rs` that affects token shapes or
grammar structure must be reflected in `grammar.js`. Practically: add a new
operator token → update both files. Restructure precedence → update
`grammar.js`. The tree-sitter grammar is a second implementation of al's
syntax; treat it as such. Until the grammar stabilizes (post-type-checker),
prefer the TextMate route.

---

## 4. VS Code Extension

Minimal directory layout:

```
editors/vscode/
  package.json
  language-configuration.json
  syntaxes/
    al.tmLanguage.json
```

### `package.json`

```json
{
  "name": "al-language",
  "displayName": "al",
  "description": "Syntax highlighting for the al language",
  "version": "0.1.0",
  "engines": { "vscode": "^1.75.0" },
  "categories": ["Programming Languages"],
  "contributes": {
    "languages": [
      {
        "id": "al",
        "aliases": ["al", "Al"],
        "extensions": [".al"],
        "configuration": "./language-configuration.json"
      }
    ],
    "grammars": [
      {
        "language": "al",
        "scopeName": "source.al",
        "path": "./syntaxes/al.tmLanguage.json"
      }
    ]
  }
}
```

### `language-configuration.json`

```json
{
  "comments": {
    "lineComment": "//"
  },
  "brackets": [
    ["(", ")"],
    ["[", "]"],
    ["{", "}"]
  ],
  "autoClosingPairs": [
    { "open": "(", "close": ")" },
    { "open": "[", "close": "]" },
    { "open": "{", "close": "}" },
    { "open": "\"", "close": "\"", "notIn": ["string", "comment"] }
  ],
  "surroundingPairs": [
    ["(", ")"],
    ["[", "]"],
    ["{", "}"],
    ["\"", "\""]
  ],
  "indentationRules": {
    "increaseIndentPattern": "\\{[^}]*$",
    "decreaseIndentPattern": "^\\s*\\}"
  },
  "onEnterRules": [
    {
      "beforeText": "\\{[^}]*$",
      "action": { "indent": "indent" }
    }
  ]
}
```

### Installing and testing

```sh
# Install vsce if needed
npm install -g @vscode/vsce

# From editors/vscode/
vsce package       # produces al-language-0.1.0.vsix
code --install-extension al-language-0.1.0.vsix
```

For development without packaging: open `editors/vscode/` as a VS Code
workspace and press F5 — it launches an Extension Development Host with the
grammar live-loaded. Open any `.al` file and use
**Developer: Inspect Editor Tokens and Scopes** (Ctrl+Shift+P) to see which
scope each token receives. This is the fastest debugging loop.

To develop without vsce at all, symlink the extension directory into VS Code's
extensions folder:

```sh
ln -s "$(pwd)/editors/vscode" ~/.vscode/extensions/al-language
```

---

## 5. GitHub Linguist

Linguist determines language detection on github.com. It uses either a
TextMate grammar (from `grammars/` in the Linguist repo) or a tree-sitter
grammar (from `vendor/parsers/`).

Requirements for inclusion:
1. The language must have a grammar (TextMate or tree-sitter).
2. The extension (`.al`) must not conflict with an existing language.
   `.al` is currently used by **AutoIt** in Linguist. A conflict resolution
   or rename to `.alang` / `.als` would be required.
3. Linguist requires evidence of real-world use: open-source repositories
   using the extension at a meaningful scale. A single repo does not pass
   the threshold.

Steps when ready:
1. Fork `github-linguist/linguist`.
2. Add the grammar file under `grammars/al.tmLanguage.json` (or register
   the tree-sitter parser in `vendor/parsers/`).
3. Add a `samples/al/` directory with representative `.al` files.
4. Update `lib/linguist/languages.yml`:
   ```yaml
   al:
     type: programming
     extensions:
       - .al
     tm_scope: source.al
     ace_mode: text
     language_id: <next available integer>
   ```
5. Run `script/bootstrap && script/update-ids` and open a PR.

The `.al` extension collision with AutoIt is the blocking issue. Consider
`.alang` as the canonical extension until the Linguist submission resolves
it — VS Code and tree-sitter don't care about Linguist naming.

This path is aspirational. Pursue it after the language has public users.

---

## 6. Pragmatic Recommendation

### Today (30 minutes)

1. Create `editors/vscode/` with the three files above
   (`package.json`, `language-configuration.json`, `syntaxes/al.tmLanguage.json`).
2. Symlink into `~/.vscode/extensions/al-language` or run `vsce package &&
   code --install-extension`.
3. Open `examples/tour/src/main.al` and verify via **Inspect Editor Tokens and Scopes**.

This covers: VS Code, any editor that loads VS Code extensions (Cursor, etc.).

For Neovim without tree-sitter, add `editors/neovim/syntax/al.vim`:

```vim
" editors/neovim/syntax/al.vim
if exists("b:current_syntax") | finish | endif

syn keyword alKeyword pub prv async const if else is ret try
syn match alComment "//.*$"
syn region alString start=+"+ end=+"+
syn match alNumber "\b[0-9]\+\b"
syn match alType "\b[A-Z][A-Za-z0-9_]*\b"
syn match alVariable "\b[a-z_][A-Za-z0-9_]*\b"
syn match alOperator "->\\|==\\|[+\-*/%^|,:<>=.]"

hi def link alKeyword  Keyword
hi def link alComment  Comment
hi def link alString   String
hi def link alNumber   Number
hi def link alType     Type
hi def link alVariable Identifier
hi def link alOperator Operator

let b:current_syntax = "al"
```

Register in `filetype.lua` or `~/.config/nvim/ftdetect/al.lua`:

```lua
vim.filetype.add({ extension = { al = "al" } })
```

### Medium-term (once grammar stabilizes)

Build the tree-sitter grammar from Section 3, register it with
`nvim-treesitter`, and submit to Linguist. The tree-sitter grammar gives
Neovim structured highlighting (block-level, not line-by-line) and enables
navigation features (folding, indent, textobjects via
`nvim-treesitter-textobjects`).

---

## 7. LSP Semantic Tokens — The "Do It Right" Path

The TextMate and tree-sitter grammars are both approximations of al's real
grammar. The only approach that is guaranteed correct is exposing the Rust
lexer/parser as a language server.

### What this involves

**Crate**: [`tower-lsp`](https://crates.io/crates/tower-lsp) — a `tower`-based
LSP server framework for Rust. Alternatively `lsp-server` (the lower-level
crate used by `rust-analyzer`). `tower-lsp` is ergonomic for small servers.

**Relevant LSP capabilities for highlighting**:
- `textDocument/semanticTokens/full` — full-file token list on open/change.
- `textDocument/semanticTokens/range` — tokens for a viewport range (optional
  optimization).
- `textDocument/semanticTokens/full/delta` — incremental token updates.

**Semantic token legend** — declared in `ServerCapabilities` at initialization:

```rust
use tower_lsp::lsp_types::{SemanticTokenType, SemanticTokensLegend};

pub fn legend() -> SemanticTokensLegend {
    SemanticTokensLegend {
        token_types: vec![
            SemanticTokenType::COMMENT,    // 0
            SemanticTokenType::STRING,     // 1
            SemanticTokenType::NUMBER,     // 2
            SemanticTokenType::TYPE,       // 3  — PascalCase: types and sum-type names
            SemanticTokenType::VARIABLE,   // 4  — snake_case: values, binders, constructors
            SemanticTokenType::OPERATOR,   // 5
            SemanticTokenType::KEYWORD,    // 6  — if/else/is/ret/try + reserved words
            SemanticTokenType::PARAMETER,  // 7  — lambda binders
        ],
        token_modifiers: vec![
            SemanticTokenModifier::DEFINITION,  // 0 — binding lhs
        ],
    }
}
```

**Token encoding** — LSP semantic tokens are encoded as a flat `Vec<u32>`
where each token is 5 integers: `[delta_line, delta_start_char, length,
token_type_index, token_modifier_bitmask]`. Deltas are relative to the
previous token. The server calls `lex()` on the document text, maps each
`Tok` to a type index, and encodes the list.

The existing `lex()` function does not return source positions. The lexer
would need to be augmented to produce `(Tok, byte_offset)` pairs — a
straightforward change since `idx` in `lex()` already tracks the byte
position. From byte offsets, compute line/column using a newline index
over the source text.

**Incremental parsing** — `tower-lsp` delivers `textDocument/didChange`
notifications with the full text (or incremental edits). For a small language
like al, re-lexing the full document on every change is fast enough. Full
incremental re-lex at each keystroke is O(n) in document size and will not be
a bottleneck below tens of thousands of lines.

**Sketch of the server**:

```rust
// src/lsp.rs (not yet written)
use tower_lsp::{Client, LanguageServer, LspService, Server};
use tower_lsp::lsp_types::*;

struct AlLanguageServer {
    client: Client,
    documents: tokio::sync::RwLock<std::collections::HashMap<Url, String>>,
}

#[tower_lsp::async_trait]
impl LanguageServer for AlLanguageServer {
    async fn initialize(&self, _: InitializeParams) -> jsonrpc::Result<InitializeResult> {
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                semantic_tokens_provider: Some(
                    SemanticTokensServerCapabilities::SemanticTokensOptions(
                        SemanticTokensOptions {
                            legend: legend(),
                            full: Some(SemanticTokensFullOptions::Bool(true)),
                            ..Default::default()
                        },
                    ),
                ),
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                ..Default::default()
            },
            ..Default::default()
        })
    }

    async fn semantic_tokens_full(
        &self,
        params: SemanticTokensParams,
    ) -> jsonrpc::Result<Option<SemanticTokensResult>> {
        let docs = self.documents.read().await;
        let text = match docs.get(&params.text_document.uri) {
            Some(text) => text,
            None => return Ok(None),
        };
        // lex() extended to return (Tok, offset) pairs
        let tokens = crate::lexer::lex_with_positions(text)
            .map_err(|_| jsonrpc::Error::internal_error())?;
        let encoded = encode_semantic_tokens(text, &tokens);
        Ok(Some(SemanticTokensResult::Tokens(SemanticTokens {
            result_id: None,
            data: encoded,
        })))
    }
    // ...
}
```

**Why this is the right long-term path**: when the type-checker lands, the
language server can emit *type-informed* semantic tokens — a binder `x` in
`x: Int = 1` gets `VARIABLE + DEFINITION`; a use-site `x` gets `VARIABLE`;
`Result` used as a type annotation gets `TYPE`; `ok(5)` has its constructor
`ok` colored as `VARIABLE` (it is a value). None of this is possible from a
TextMate or tree-sitter grammar without re-implementing type inference. LSP is
the only approach that scales to the full language.

**Prerequisite**: extend `lex()` to return source spans (or add a parallel
`lex_with_positions()` variant). Everything else is wiring.
