//! Compiled artifacts — the `compile → artifact → run` pipeline.
//!
//! A project's source compiles to a serialized AST artifact under `tgt/`, which
//! `alda run` loads and executes on the VM without re-lexing or re-parsing. The
//! artifact is the validated program tree; it is rebuilt when the source
//! changes, detected by a content hash baked into the artifact path.
//!
//! Two on-disk encodings, both `.alc`: **JSON** (default — human-readable, open
//! it like any text file) and **binary** (bincode — compact). The writer is
//! chosen by `ALDA_ARTIFACT` (`json` | `bin`); the loader auto-detects, so a
//! `tgt/` holding either format just works and switching writers is seamless.
//!
//! Scope: the *entry program* is what gets cached. Nested function bodies still
//! ride as AST inside the bytecode and compile lazily at call time; a fully
//! flattened bytecode (bodies as standalone chunks) needs a VM-specific closure
//! value and is deferred. The principle — produce an artifact, run the artifact
//! — holds: a cached run never touches the lexer or parser.

use std::path::Path;
use std::path::PathBuf;

use crate::front::ast::Expr;
use crate::runtime::eval::Env;
use crate::runtime::eval::Value;

/// Artifact format version. Bumped whenever the AST or this encoding changes, so
/// a stale artifact from an older `alda` is rejected and rebuilt rather than
/// mis-decoded.
const FORMAT_VERSION: u32 = 1;

/// A serialized program: the format version plus its statement tree.
#[derive(serde::Serialize, serde::Deserialize)]
struct Artifact {
    version: u32,
    program: Vec<Expr>,
}

/// On-disk encoding. JSON is the default — readable and openable as text; binary
/// (bincode) is compact. Selected for *writing* via `ALDA_ARTIFACT`; reading
/// auto-detects, so both coexist.
enum Encoding {
    Json,
    Binary,
}

impl Encoding {
    /// The writer encoding from `ALDA_ARTIFACT` (`bin`/`binary` → binary,
    /// anything else including unset → JSON).
    fn selected() -> Encoding {
        match std::env::var("ALDA_ARTIFACT").as_deref() {
            Ok("bin" | "binary") => Encoding::Binary,
            _ => Encoding::Json,
        }
    }
}

/// Run `path`'s source on the VM, using a `tgt/` artifact when one is fresh.
///
/// The artifact lives at `<root>/tgt/<stem>-<hash>.alc`, where `root` is the
/// project root and `hash` is the source content hash — so editing the source
/// changes the path, missing the stale artifact and triggering a rebuild. On a
/// hit the program is decoded and run with no lex/parse; on a miss it is parsed,
/// the artifact is written (best-effort), and the program runs.
pub fn run_cached(path: &str, root: &Path, env: &Env) -> anyhow::Result<(Value, Env)> {
    let src = std::fs::read_to_string(path).map_err(|err| anyhow::anyhow!("{path}: {err}"))?;
    let program = match load(path, root, &src)? {
        Some(program) => program,
        None => {
            let program = crate::front::parser::parse(crate::front::lexer::lex(&src)?)?;
            store(path, root, &src, &program);
            program
        }
    };
    crate::vm::run_program(&program, env)
}

/// The artifact path for `source` under `root`: `<root>/tgt/<stem>-<hash>.alc`.
fn artifact_path(source: &str, root: &Path, src: &str) -> PathBuf {
    let stem = Path::new(source)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("program");
    root.join("tgt")
        .join(format!("{stem}-{:016x}.alc", hash(src)))
}

/// Load and decode the artifact for `source` if it exists and matches the
/// current format version. Auto-detects the encoding: a JSON artifact is valid
/// UTF-8 starting with `{`, so try JSON first and fall back to binary. A decode
/// failure or version mismatch returns `None` (rebuild), never an error — a
/// corrupt cache must not break a run.
fn load(source: &str, root: &Path, src: &str) -> anyhow::Result<Option<Vec<Expr>>> {
    let path = artifact_path(source, root, src);
    let Ok(bytes) = std::fs::read(&path) else {
        return Ok(None);
    };
    let decoded = serde_json::from_slice::<Artifact>(&bytes)
        .ok()
        .or_else(|| bincode::deserialize::<Artifact>(&bytes).ok());
    match decoded {
        Some(artifact) if artifact.version == FORMAT_VERSION => Ok(Some(artifact.program)),
        _ => Ok(None),
    }
}

/// Encode and write the artifact (creating `tgt/` as needed) in the selected
/// encoding. Best-effort: a write failure (read-only dir, etc.) is ignored —
/// caching is an optimization, never a correctness requirement, so a run
/// proceeds regardless.
fn store(source: &str, root: &Path, src: &str, program: &[Expr]) {
    let artifact = Artifact {
        version: FORMAT_VERSION,
        program: program.to_vec(),
    };
    let bytes = match Encoding::selected() {
        Encoding::Json => serde_json::to_vec_pretty(&artifact).ok(),
        Encoding::Binary => bincode::serialize(&artifact).ok(),
    };
    let Some(bytes) = bytes else {
        return;
    };
    let path = artifact_path(source, root, src);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&path, bytes);
}

/// FNV-1a over the source bytes — a small, dependency-free content hash. Used
/// only for cache keying, not security, so collision-resistance isn't a concern.
fn hash(src: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in src.bytes() {
        h ^= u64::from(byte);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}
