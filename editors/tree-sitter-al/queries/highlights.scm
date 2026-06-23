; al tree-sitter highlights

(comment) @comment

(string) @string

(integer) @number

(unit) @constant.builtin

; PascalCase identifiers: types, constructors, tags
(type_identifier) @type

; Binding name — definition site
(binding name: (identifier) @variable.definition)
(binding name: (type_identifier) @type.definition)

; Type annotation in binding
(binding type: (type_identifier) @type)

; Pattern nodes
(typed_pattern name: (identifier) @variable.parameter)
(typed_pattern type: (type_identifier) @type)
(tag_pattern (type_identifier) @type)
(bind_pattern (identifier) @variable.parameter)

; Field labels
(field label: (identifier) @property)

; Variable references (catch-all for identifier)
(identifier) @variable

; Brackets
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

; Reserved keywords (currently lex as identifiers)
((identifier) @keyword
  (#match? @keyword "^(pub|prv|async|const)$"))
