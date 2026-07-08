; al syntax highlights for Zed.
; Capture choices favor *visible distinctness* on the default theme: bracket
; families and the type-algebra operators map to colored captures rather than
; the (often-uncolored) @punctuation.* family.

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
; value math + comparison
["+" "-" "*" "/" "%" "^" "==" "<" ">"] @operator
; type algebra — `->` (function), `|` (sum), `:` (has-type), `&` (bound) read
; distinctly from value math, reinforcing the symbol layer
["->" "|" ":" "&"] @keyword
[","] @punctuation.delimiter
; binding, projection, pipe
["=" "." "|>"] @operator

; ── three bracket families, visibly distinct ─────────────────────────
; `()` grouping/products, `[]` lists + capture groups, `{}` blocks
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
