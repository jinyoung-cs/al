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
(PascalCase → type, snake_case → value) are detectable by regex.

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
is a type/constructor (`entity.name.type.al`); any starting with lowercase or
`_` is a value/variable (`variable.other.al`). This maps directly to the
parser's `atom` rule:

```rust
// parser.rs atom()
Tok::Ident(name) => Ok(match name.chars().next() {
    Some(first) if first.is_uppercase() => Expr::Tag(name),
    _ => Expr::Var(name),
}),
```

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
      "comment": "Reserved words — none implemented yet, but scoped for future use.",
      "name": "keyword.control.al",
      "match": "\\b(pub|prv|async|const)\\b"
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
      "comment": "PascalCase identifier — type, constructor, or tag.",
      "name": "entity.name.type.al",
      "match": "\\b[A-Z][A-Za-z0-9_]*\\b"
    },
    "variable": {
      "comment": "snake_case identifier — value or binder.",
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
| `keyword.control.al` | `pub prv async const` (reserved, unimplemented) |
| `keyword.operator.arrow.al` | `->` (lambda + match-arm separator) |
| `keyword.operator.comparison.al` | `== < >` |
| `keyword.operator.assignment.al` | `=` (binding) |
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

The precedence levels map directly from `parser.rs`'s comment:
`= < , < | < == < > < + - < * / % < ^ < application/. < atom`

tree-sitter uses numeric precedences; higher = tighter binding.

```js
// editors/tree-sitter-al/grammar.js
module.exports = grammar({
  name: 'al',

  extras: $ => [/\s/, $.comment],

  // Newlines act as separators at top-level and inside `{}` but are
  // insignificant inside `()` and `[]`. tree-sitter handles this via
  // the `supertypes` / `word` rules; simplest approach: treat newlines
  // as whitespace (extras) and let the grammar be newline-insensitive
  // for highlighting purposes. Statement separation is semantic, not
  // required for accurate highlighting.
  word: $ => $.identifier,

  rules: {
    source_file: $ => repeat($._statement),

    _statement: $ => choice(
      $.binding,
      $._expr,
    ),

    // `ident (: type)? = expr`
    binding: $ => seq(
      field('name', $.identifier),
      optional(seq(':', $._type_expr)),
      '=',
      field('value', $._expr),
    ),

    _type_expr: $ => $._expr, // types are expressions in al

    _expr: $ => choice(
      $.sum_expr,
      $.lambda,
      $.binary_expr,
      $.unary_expr,
      $.application,
      $.dot_expr,
      $._atom,
    ),

    // `A | B | C`
    sum_expr: $ => prec.left(1, seq(
      $._expr,
      repeat1(seq('|', $._expr)),
    )),

    // `pat -> body` or `a, b -> body` (comma-separated arms inside parens)
    lambda: $ => prec.right(2, seq(
      $.pattern,
      '->',
      $._expr,
    )),

    pattern: $ => choice(
      // `n -> body`  (catch-all binder)
      $.identifier,
      // `x: Tag -> body`  (payload-binding arm)
      seq($.identifier, ':', $.type_identifier),
      // `Tag -> body`  (nullary tag arm)
      $.type_identifier,
    ),

    binary_expr: $ => choice(
      // comparison: prec 3
      prec.left(3, seq($._expr, choice('==', '<', '>'), $._expr)),
      // additive: prec 4
      prec.left(4, seq($._expr, choice('+', '-'), $._expr)),
      // multiplicative: prec 5
      prec.left(5, seq($._expr, choice('*', '/', '%'), $._expr)),
      // exponentiation: prec 6, right-associative
      prec.right(6, seq($._expr, '^', $._expr)),
    ),

    unary_expr: $ => prec(7, seq('-', $._expr)),

    // application: `f x`  (juxtaposition, tightest non-atom)
    application: $ => prec.left(8, seq($._expr, $._atom)),

    // `.` projection / reverse-apply: same level as application
    dot_expr: $ => prec.left(8, seq($._expr, '.', $._expr)),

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

    paren_expr: $ => seq('(', $._expr, ')'),

    block: $ => seq('{', repeat($._statement), '}'),

    list: $ => seq('[', commaSep($._expr), ']'),

    unit: $ => seq('(', ')'),

    integer: $ => /[0-9]+/,

    string: $ => seq('"', /[^"]*/, '"'),

    // PascalCase: type, tag, constructor
    type_identifier: $ => /[A-Z][A-Za-z0-9_]*/,

    // snake_case: value, binder
    identifier: $ => /[a-z_][A-Za-z0-9_]*/,

    comment: $ => /\/\/.*/,
  },
});

function commaSep(rule) {
  return optional(seq(rule, repeat(seq(',', rule))));
}
```

### `highlights.scm`

```scheme
; editors/tree-sitter-al/queries/highlights.scm

(comment) @comment

(string) @string

(integer) @number

(unit) @constant.builtin

; PascalCase = type / constructor / tag
(type_identifier) @type

; binding lhs is a definition site
(binding name: (identifier) @variable.definition)

; lambda pattern binder
(pattern (identifier) @variable.parameter)

; catch-all: any other identifier is a variable reference
(identifier) @variable

; operators
["+" "-" "*" "/" "%" "^"] @operator
["==" "<" ">"] @operator
["|" ","] @operator
["->" "=" ":" "."] @operator

; reserved keywords (unimplemented, but lex as identifiers currently)
; when they become tokens, add: (keyword) @keyword
((identifier) @keyword
  (#match? @keyword "^(pub|prv|async|const)$"))
```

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

syn keyword alKeyword pub prv async const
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
            SemanticTokenType::TYPE,       // 3  — PascalCase idents
            SemanticTokenType::VARIABLE,   // 4  — snake_case idents
            SemanticTokenType::OPERATOR,   // 5
            SemanticTokenType::KEYWORD,    // 6  — pub/prv/async/const when added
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
`Circle` used as a constructor gets `TYPE`; `Circle` used as a pattern tag
also gets `TYPE`. None of this is possible from a TextMate or tree-sitter
grammar without re-implementing type inference. LSP is the only approach that
scales to the full language.

**Prerequisite**: extend `lex()` to return source spans (or add a parallel
`lex_with_positions()` variant). Everything else is wiring.
