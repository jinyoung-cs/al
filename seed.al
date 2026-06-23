// seed — the al project marker. This file IS al: a record of project config.
// Its presence here defines the project root; ambient names (std, examples)
// resolve as siblings of this file.

name = "al"
version = "0.1.0"

// modules to make ambient without qualification (explicit, not magic).
prelude = ["std"]

name, version, prelude
