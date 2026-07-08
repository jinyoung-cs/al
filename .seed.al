// seed — the workspace marker for the al repo. This file IS al: a record of
// config. Its presence defines the repo root, so std/ resolves here and pods
// declared by nested example projects (examples/*/seed.al) find it by walking
// up the directory tree.

name = "al"
version = (major = 0, minor = 4, patch = 0)

// pods available unqualified-by-prelude to files run from the repo root.
prelude = ["std"]

name, version, prelude
