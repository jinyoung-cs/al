; al syntax highlights for Zed.
; Capture choices favor *visible distinctness* on the default theme: bracket
; families and the type-algebra operators map to colored captures rather than
; the (often-uncolored) @punctuation.* family.

(comment) @comment
(string) @string
(integer) @number
(unit) @constant.builtin

; PascalCase: types, constructors, tags
(type_identifier) @type

; ── identifier roles (catch-all first; specific roles override) ──────
(identifier) @variable
(binding name: (identifier) @variable)
(typed_pattern name: (identifier) @variable.parameter)
(bind_pattern (identifier) @variable.parameter)
(field label: (identifier) @property)
; a call head `foo(...)` reads as a function
(application function: (identifier) @function)

; ── operators ────────────────────────────────────────────────────────
; value math + comparison
["+" "-" "*" "/" "%" "^" "==" "<" ">"] @operator
; type algebra — `->` (function), `|` (sum), `:` (label/annotation) read
; distinctly from value math, reinforcing the symbol layer
["->" "|" ":"] @keyword
["," ] @punctuation.delimiter
; binding + projection + try
["=" "." "?"] @operator

; ── three bracket families, visibly distinct ─────────────────────────
["(" ")"] @operator
["[" "]"] @type
["{" "}"] @function

; reserved keywords (lex as identifiers until implemented)
((identifier) @keyword
  (#match? @keyword "^(pub|prv|async|const)$"))
