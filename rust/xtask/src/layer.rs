//! The layer of an image: a tar with the binary, the same bytes on every host.

use tar::{Builder, EntryType, Header};

use crate::Result;

/// Where the binary lies in the image.
pub(crate) const DIRECTORY: &str = "app";

/// The mode of the directory and of the binary.
const MODE: u32 = 0o755;

/// The layer with `binary` as `app/<name>`.
///
/// It comes out byte for byte the same on every host and every run: the
/// entries are in a fixed order, owned by root, dated at the epoch, with no
/// extended attributes, in the plain ustar format. (The system `tar` differs
/// between GNU and macOS; this does not.) The image tool compresses it.
pub(crate) fn build(name: &str, binary: &[u8]) -> Result<Vec<u8>> {
    let mut archive = Builder::new(Vec::new());

    let mut directory = header(EntryType::Directory, 0);
    archive.append_data(&mut directory, format!("{DIRECTORY}/"), std::io::empty())?;

    let mut file = header(EntryType::Regular, u64::try_from(binary.len())?);
    archive.append_data(&mut file, format!("{DIRECTORY}/{name}"), binary)?;

    // `into_inner` writes the end of the archive.
    Ok(archive.into_inner()?)
}

/// A header with the fields that make the layer the same everywhere.
fn header(kind: EntryType, size: u64) -> Header {
    let mut header = Header::new_ustar();
    header.set_entry_type(kind);
    header.set_mode(MODE);
    header.set_uid(0);
    header.set_gid(0);
    header.set_mtime(0);
    header.set_size(size);
    header
}

#[cfg(test)]
mod tests {
    use tar::Archive;

    use super::build;

    #[test]
    fn holds_the_directory_and_the_binary_owned_by_root_at_the_epoch() {
        let layer = build("hello_world", b"binary").unwrap();

        let mut archive = Archive::new(layer.as_slice());
        let mut seen = Vec::new();
        for entry in archive.entries().unwrap() {
            let entry = entry.unwrap();
            let header = entry.header();
            seen.push((
                entry.path().unwrap().to_string_lossy().into_owned(),
                header.mode().unwrap(),
                header.uid().unwrap(),
                header.gid().unwrap(),
                header.mtime().unwrap(),
                header.size().unwrap(),
            ));
        }

        assert_eq!(
            seen,
            [
                ("app/".to_owned(), 0o755, 0, 0, 0, 0),
                ("app/hello_world".to_owned(), 0o755, 0, 0, 0, 6),
            ]
        );
    }

    #[test]
    fn is_the_same_bytes_every_time() {
        assert_eq!(
            build("hello_world", b"binary").unwrap(),
            build("hello_world", b"binary").unwrap()
        );
    }
}
