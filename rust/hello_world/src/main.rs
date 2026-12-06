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

use std::io::Write;

use mimalloc::MiMalloc;

/// All Rust allocations go through mimalloc.
#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

/// The line the program prints for `values`.
fn greeting(values: &[u32]) -> String {
    format!("Hello, world from Tokio: {values:?}")
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let values: Vec<u32> = vec![1, 2, 3];

    writeln!(std::io::stdout().lock(), "{}", greeting(&values))
}

#[cfg(test)]
mod tests {
    use super::greeting;

    #[test]
    fn greeting_lists_the_values() {
        assert_eq!(greeting(&[1, 2, 3]), "Hello, world from Tokio: [1, 2, 3]");
    }
}
