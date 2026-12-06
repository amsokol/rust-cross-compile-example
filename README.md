# Rust Cross-Compile Example

Build a Rust program for Linux on macOS or Linux, for both `linux/amd64` and
`linux/arm64`, and pack the two binaries into one OCI image index. No Bazel, no
Docker daemon, and no CI needed: one machine does it all. A GitHub Actions
workflow runs the same chain and publishes the result.

The program is a small Tokio service with the [mimalloc] allocator. The point
is the chain around it:

```text
cargo zigbuild  →  two binaries  →  two images (crane)  →  one OCI image index
```

## How it works

- **Cross build: [cargo-zigbuild].** zig is the linker and the C compiler (mimalloc
  has C code), so there are no sysroots to build or fetch. It runs the same on
  macOS and Linux.
- **glibc, dynamic.** The binaries link against glibc 2.41 (`GLIBC` in
  `mise.toml`): zig uses only the symbols of that version, so they run on any
  system with glibc 2.41 or newer. That is the base image, [distroless/cc-debian13],
  which is pinned by digest (`BASE_IMAGE`).
- **Images: [crane].** Each image is the base image plus one layer with the
  binary. Nothing is run while building, so no emulation is needed. crane works
  through a registry: `mise run image` starts a throwaway one on a free local port,
  builds `amd64` and `arm64`, joins them in an index, writes it to `dist/oci` as an
  OCI layout, and stops the registry. Nothing is pushed anywhere.
- **Tasks in Rust: [xtask].** The work around crane is not a shell script but a
  crate of the workspace, `rust/xtask`, run as `cargo xtask image`. It is the
  same Rust, the same lints and the same tests as the rest of the code, and
  it runs the same on macOS and Linux: no bash 3.2 or GNU/BSD `tar` to
  care about.
- **Reproducible.** The layer is written by the `tar` crate: a fixed order, owner
  root and mtime of the epoch, no extended attributes. The same sources give the
  same digests on every run, after a clean rebuild too. The paths of the build
  machine (the Cargo home, the checkout) are remapped in `mise.toml`, so they do
  not end up in the binaries, which makes the digests independent of the
  machine and of the user too.
- **CPU levels.** One build per architecture, no variants of the image:
  `x86-64-v2` for amd64 (`.cargo/config.toml`), the ARMv8.0-A baseline for arm64.
  Code that profits from newer instructions picks them at run time, as many
  libraries do.
- **mise** installs and pins every tool (`mise.toml`, `mise.lock`) and runs the
  tasks. It also clears `RUSTFLAGS` and `CARGO_PROFILE_RELEASE_*` of the shell, so
  the build does not depend on it.

## Usage

Install [mise], then:

```sh
mise install        # the tools, at the versions of mise.lock
mise run all        # gate, cross build, image index in dist/oci, vulnerability scan
```

| Task                | What it does                                                            |
| ------------------- | ----------------------------------------------------------------------- |
| `mise run gate`     | The check before a commit: rustfmt, clippy, cargo-deny, cargo-shear, markdownlint, tests |
| `mise run build`    | Release binaries in `target/<triple>/release/hello_world`               |
| `mise run image`    | `build`, then the image index in `dist/oci`                             |
| `mise run scan:image` | `image`, then [grype] over both platforms of the index in `dist/oci`   |
| `mise run all`      | `gate`, then `scan:image` (which makes the image first)                 |
| `mise run format`   | rustfmt in place                                                        |

The result:

```text
dist/oci/            OCI layout: oci-layout, index.json, blobs/
dist/layer-*.tar     the layers
```

To try it, serve a registry, push the layout to it and run the image:

```sh
crane registry serve --address 127.0.0.1:5000 &
crane push dist/oci 127.0.0.1:5000/hello_world:latest
crane manifest 127.0.0.1:5000/hello_world:latest        # the index: amd64 and arm64
docker run --rm --network host 127.0.0.1:5000/hello_world:latest
```

The same `crane push` puts the index in a real registry. To run the `arm64` image
on an amd64 machine, Docker needs qemu-binfmt; the build itself does not.

## CI

[`.github/workflows/ci.yml`](.github/workflows/ci.yml) runs the same
`mise run all` on an amd64 runner. It then pushes `dist/oci` to a throwaway local
registry and runs both images, `arm64` under qemu, to see that each prints its
line. Only here is Docker used, and only to run the result. On `main` and on `v*`
tags the job pushes `dist/oci` to `ghcr.io/<owner>/<repository>` with
`crane push`: the index and both images, with the digests of the CI build. Pull
requests and other branches only build and run. The image carries
the label `org.opencontainers.image.source` (`IMAGE_SOURCE` in `mise.toml`), which
links the package to the repository.

## Lints

The rules are strict, for a code base that is not meant to panic: `clippy::pedantic`
is denied, so are `unwrap`, `expect`, `panic!`, indexing, `println!`, `dbg!` and
`unsafe` (`Cargo.toml`, `clippy.toml`). Tests may panic.

mimalloc is Microsoft's own Rust binding, taken from git by the tag of a release:
the crate of that name on crates.io is another project. Crate versions less than two
days old are not taken (`.cargo/config.toml`), nor are tools mise resolves itself.

## License

MIT, see [LICENSE](LICENSE).

[mimalloc]: https://github.com/microsoft/mimalloc
[xtask]: https://github.com/matklad/cargo-xtask
[cargo-zigbuild]: https://github.com/rust-cross/cargo-zigbuild
[crane]: https://github.com/google/go-containerregistry/tree/main/cmd/crane
[grype]: https://github.com/anchore/grype
[distroless/cc-debian13]: https://github.com/GoogleContainerTools/distroless
[mise]: https://mise.jdx.dev
