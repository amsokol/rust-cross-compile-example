//! `cargo xtask image`: the OCI image index of the release binaries.
//!
//! Each image is the base image plus one layer with the binary. Nothing is run
//! while building, so no emulation is needed. crane works through a registry,
//! so a throwaway one runs on a free local port while the images are made;
//! the result is written to `dist/oci` as an OCI layout and the registry is
//! stopped. Nothing is pushed anywhere.
//!
//! The environment is that of `mise.toml`: `BASE_IMAGE`, `IMAGE_NAME` and
//! `IMAGE_SOURCE` (the repository, as the image label registries use to link
//! a package to it). The binaries come from `mise run build`.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::Result;
use crate::crane::{self, Registry};
use crate::layer;

/// The binary of the workspace the images carry.
const BINARY: &str = "hello_world";

/// A platform of the index and the Rust target that builds for it.
struct Platform {
    /// The name of the platform in the image: `linux/<architecture>`.
    architecture: &'static str,
    /// The target triple of the binary.
    triple: &'static str,
}

/// The platforms of the index, in its order.
const PLATFORMS: [Platform; 2] = [
    Platform {
        architecture: "amd64",
        triple: "x86_64-unknown-linux-gnu",
    },
    Platform {
        architecture: "arm64",
        triple: "aarch64-unknown-linux-gnu",
    },
];

pub(crate) fn run() -> Result<()> {
    let base = variable("BASE_IMAGE")?;
    let name = variable("IMAGE_NAME")?;
    let source_label = format!(
        "org.opencontainers.image.source={}",
        variable("IMAGE_SOURCE")?
    );

    let root = workspace_root()?;
    let dist = root.join("dist");
    match fs::remove_dir_all(&dist) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    fs::create_dir_all(&dist)?;

    // The layers, one per platform.
    for platform in &PLATFORMS {
        let binary_path = root
            .join("target")
            .join(platform.triple)
            .join("release")
            .join(BINARY);
        let binary = fs::read(&binary_path).map_err(|error| {
            format!(
                "cannot read {} (run `mise run build`): {error}",
                binary_path.display()
            )
        })?;
        fs::write(layer_path(&dist, platform), layer::build(BINARY, &binary)?)?;
    }

    // The images and the index, through a registry that lives as long as `registry`.
    let registry = Registry::start(&dist.join("registry.log"))?;
    let repository = format!("{}/{name}", registry.address());
    let entrypoint = format!("/{}/{BINARY}", layer::DIRECTORY);

    for platform in &PLATFORMS {
        let tag = tag(&repository, platform);
        // `--platform` picks this architecture out of the base image's index.
        crane::run(&[
            "append",
            "--platform",
            &format!("linux/{}", platform.architecture),
            "--base",
            &base,
            "--new_layer",
            utf8(&layer_path(&dist, platform))?,
            "--new_tag",
            &tag,
        ])?;
        crane::run(&[
            "mutate",
            &tag,
            "--entrypoint",
            &entrypoint,
            "--label",
            &source_label,
            "--tag",
            &tag,
        ])?;
    }

    let index = format!("{repository}:latest");
    let mut arguments = vec!["index", "append", "--tag", &index];
    let tags: Vec<String> = PLATFORMS.iter().map(|p| tag(&repository, p)).collect();
    for tag in &tags {
        arguments.extend(["--manifest", tag]);
    }
    crane::run(&arguments)?;

    // The OCI layout: oci-layout, index.json and blobs/.
    crane::run(&["pull", "--format=oci", &index, utf8(&dist.join("oci"))?])?;

    let mut out = io::stdout().lock();
    writeln!(out, "image index written to dist/oci")?;
    writeln!(out, "digest: {}", crane::run(&["digest", &index])?)?;
    for (platform, tag) in PLATFORMS.iter().zip(&tags) {
        writeln!(
            out,
            "  linux/{}  {}",
            platform.architecture,
            crane::run(&["digest", tag])?
        )?;
    }
    Ok(())
}

/// The image of `platform` in `repository`: `<repository>:<architecture>`.
fn tag(repository: &str, platform: &Platform) -> String {
    format!("{repository}:{}", platform.architecture)
}

/// Where the layer of `platform` is written.
fn layer_path(dist: &Path, platform: &Platform) -> PathBuf {
    dist.join(format!("layer-{}.tar", platform.architecture))
}

/// An environment variable of `mise.toml`.
fn variable(name: &str) -> Result<String> {
    std::env::var(name).map_err(|error| format!("{name}: {error} (run through mise)").into())
}

/// The root of the workspace: this crate is `rust/xtask` in it.
fn workspace_root() -> Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .map(Path::to_path_buf)
        .ok_or_else(|| "cannot find the root of the workspace".into())
}

/// `path` as text, for the command line of crane.
fn utf8(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| format!("{} is not valid UTF-8", path.display()).into())
}
