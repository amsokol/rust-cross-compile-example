//! The `xtask` pattern: the tasks of the workspace are a Rust program in the
//! workspace, run as `cargo xtask <task>` (the alias is in `.cargo/config.toml`).
//! Nothing but Cargo and the tools mise installs is needed to run them.

// Tests may panic. clippy.toml covers `unwrap`, `expect`, `panic!` and indexing;
// the rest of the no-panic lints (Cargo.toml) are allowed here, in test builds only.
#![cfg_attr(
    test,
    allow(
        clippy::disallowed_macros,
        clippy::string_slice,
        clippy::todo,
        clippy::unimplemented,
        clippy::unreachable,
        reason = "tests may panic"
    )
)]

mod crane;
mod image;
mod layer;

use std::error::Error;
use std::process::ExitCode;

/// What a task returns: any error, with its message for the person at the terminal.
pub(crate) type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> ExitCode {
    let result = match std::env::args().nth(1).as_deref() {
        Some("image") => image::run(),
        Some(other) => Err(format!("unknown task `{other}`; the tasks: image").into()),
        None => Err("usage: cargo xtask <task>; the tasks: image".into()),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask: {error}");
            ExitCode::FAILURE
        }
    }
}
