#include "tree_sitter/parser.h"
#include <stdlib.h>
#include <string.h>

// Tokens produced by this scanner (indices must match `externals` in grammar.js)
typedef enum {
  NEWLINE,   // significant statement separator (\n or ;)
  SPACE,     // insignificant newline inside () or []
} TokenType;

// We track open bracket depth to know whether newlines are significant.
// Only `(` and `[` suppress newlines; `{` does not.
typedef struct {
  int paren_depth;   // depth of ( and [ nesting
} Scanner;

void *tree_sitter_al_external_scanner_create(void) {
  Scanner *s = calloc(1, sizeof(Scanner));
  return s;
}

void tree_sitter_al_external_scanner_destroy(void *payload) {
  free(payload);
}

unsigned tree_sitter_al_external_scanner_serialize(void *payload, char *buffer) {
  Scanner *s = (Scanner *)payload;
  if (TREE_SITTER_SERIALIZATION_BUFFER_SIZE < sizeof(int)) return 0;
  memcpy(buffer, &s->paren_depth, sizeof(int));
  return sizeof(int);
}

void tree_sitter_al_external_scanner_deserialize(
  void *payload,
  const char *buffer,
  unsigned length
) {
  Scanner *s = (Scanner *)payload;
  if (length >= sizeof(int)) {
    memcpy(&s->paren_depth, buffer, sizeof(int));
  } else {
    s->paren_depth = 0;
  }
}

bool tree_sitter_al_external_scanner_scan(
  void *payload,
  TSLexer *lexer,
  const bool *valid_symbols
) {
  Scanner *s = (Scanner *)payload;

  // Skip horizontal whitespace — it's already in extras but we also skip
  // here to reach the next significant character.
  while (lexer->lookahead == ' ' || lexer->lookahead == '\t' || lexer->lookahead == '\r') {
    lexer->advance(lexer, true);
  }

  // Track bracket depth by observing open/close brackets.
  // Note: the main grammar will also consume these tokens, but we peek at
  // them here to update our depth counter.
  if (lexer->lookahead == '(' || lexer->lookahead == '[') {
    s->paren_depth++;
    return false;
  }
  if (lexer->lookahead == ')' || lexer->lookahead == ']') {
    if (s->paren_depth > 0) s->paren_depth--;
    return false;
  }
  // `{` and `}` don't affect newline significance in our model
  // (newlines remain significant inside {})

  if (lexer->lookahead == '\n' || lexer->lookahead == ';') {
    if (s->paren_depth > 0) {
      // Inside () or [] — newlines are insignificant, consume as whitespace
      while (lexer->lookahead == '\n' || lexer->lookahead == ';' ||
             lexer->lookahead == ' ' || lexer->lookahead == '\t' || lexer->lookahead == '\r') {
        lexer->advance(lexer, true);
      }
      // Don't emit a token — just consumed whitespace
      return false;
    }

    // At top level or inside {} — emit a NEWLINE token if it's valid here
    if (valid_symbols[NEWLINE]) {
      // Consume all consecutive newlines/semicolons and horizontal whitespace
      while (lexer->lookahead == '\n' || lexer->lookahead == ';' ||
             lexer->lookahead == ' ' || lexer->lookahead == '\t' || lexer->lookahead == '\r') {
        lexer->advance(lexer, false);
      }
      lexer->result_symbol = NEWLINE;
      return true;
    }
  }

  return false;
}
