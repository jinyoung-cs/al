# al Editor Support

## tree-sitter grammar

Located at `editors/tree-sitter-al/`.

### Testing

```sh
cd editors/tree-sitter-al

# Regenerate the parser (required after grammar.js changes)
tree-sitter generate

# Parse the example files — zero ERROR nodes expected
tree-sitter parse ../../examples/tour.al
tree-sitter parse ../../examples/fizzbuzz.al
tree-sitter parse ../../examples/shapes.al

# Highlight (requires tree-sitter init-config and parser discovery)
tree-sitter highlight ../../examples/tour.al
```

The grammar handles al's newline-sensitive syntax using explicit `_sep` tokens
at top-level and block scope, while allowing optional `_nl` inside `()` and `[]`.

## Zed extension

Located at `editors/zed-al/`. This is a **dev extension** — no build step required.

### Installing in Zed

1. Open Zed.
2. Open the command palette: `Cmd+Shift+P` (macOS) or `Ctrl+Shift+P` (Linux).
3. Run **zed: install dev extension**.
4. Select the `editors/zed-al/` directory.
5. Open any `.al` file — syntax highlighting is applied immediately.

### Grammar note

The `[grammars.al]` section in `extension.toml` uses `path = "../tree-sitter-al"`
to reference the local grammar. Zed will compile the grammar's C source on first
load. If your Zed version requires a remote git URL instead of a local path,
initialize `editors/tree-sitter-al/` as a git repository and update
`extension.toml`:

```toml
[grammars.al]
repository = "file:///absolute/path/to/editors/tree-sitter-al"
rev = "HEAD"
```

### Highlights

Zed highlight capture names used:

| Capture | Token |
|---|---|
| `@comment` | `// ...` |
| `@string` | `"..."` |
| `@number` | integer literals |
| `@constant.builtin` | `()` unit |
| `@type` | PascalCase identifiers |
| `@variable` | snake_case identifiers |
| `@property` | record field labels |
| `@operator` | `+ - * / % ^ == < > \| -> = : . ,` |
| `@keyword` | `pub prv async const` (reserved, lex as identifiers) |
