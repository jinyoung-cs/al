; al syntax highlights for Zed

(comment) @comment

(string) @string

(integer) @number

(unit) @constant.builtin

; PascalCase: types, constructors, tags
(type_identifier) @type

; Binding definitions
(binding name: (identifier) @variable)
(binding name: (type_identifier) @type)

; Type annotation in binding
(binding type: (type_identifier) @type)

; Patterns
(typed_pattern name: (identifier) @variable)
(typed_pattern type: (type_identifier) @type)
(tag_pattern (type_identifier) @type)
(bind_pattern (identifier) @variable)

; Field labels
(field label: (identifier) @property)

; Variable references
(identifier) @variable

; Brackets — colored distinctly (Zed pairs/rainbows @punctuation.bracket)
["(" ")" "[" "]" "{" "}"] @punctuation.bracket

; Operators
["+" "-" "*" "/" "%" "^"] @operator
["==" "<" ">"] @operator
["|"] @operator
["->"] @operator
["="] @operator
[":"] @operator
["."] @operator
[","] @punctuation.delimiter

; Reserved keywords (lex as identifiers currently)
((identifier) @keyword
  (#match? @keyword "^(pub|prv|async|const)$"))
