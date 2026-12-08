//! Unpacking plugin archives (`.zip`, `.tar.gz`) in memory, refusing anything that could escape
//! the plugin's folder, exhaust the disk, or smuggle in files the CMS doesn't expect.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

/// The files a plugin package may contain, and the largest size each may have.
pub const ALLOWED_FILES: [(&str, u64); 7] = [
    ("plugin.toml", 64 * 1024),
    ("plugin.wasm", 20 * 1024 * 1024),
    ("icon.svg", 64 * 1024),
    ("style.css", 64 * 1024),
    ("script.js", 256 * 1024),
    ("README.md", 256 * 1024),
    ("LICENSE", 64 * 1024),
];

pub const MAX_ARCHIVE_BYTES: usize = 24 * 1024 * 1024;
const MAX_UNPACKED_BYTES: u64 = 32 * 1024 * 1024;
const MAX_PACKAGE_ENTRIES: usize = 50;
const MAX_SOURCE_ENTRIES: usize = 5_000;

/// How strictly to treat files the CMS doesn't know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contents {
    /// A plugin package: anything besides the allowed files rejects the archive.
    Package,
    /// A repository's source archive: only the allowed files at its root are taken, the rest skipped.
    Source,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ArchiveError {
    #[error("The file is not a .zip or .tar.gz archive.")]
    UnknownFormat,
    #[error("The archive is damaged or can't be read.")]
    Corrupt,
    #[error("The archive is too large.")]
    TooLarge,
    #[error("The archive contains too many files.")]
    TooManyEntries,
    #[error("The archive contains an unsafe path: {0}")]
    UnsafePath(String),
    #[error("The archive contains a link, which plugins can't include: {0}")]
    Link(String),
    #[error("The archive contains a file plugins can't include: {0}")]
    UnexpectedFile(String),
    #[error("{0} is larger than allowed.")]
    FileTooLarge(String),
    #[error("The archive contains {0} more than once.")]
    Duplicate(String),
    #[error("The archive has no plugin.toml.")]
    MissingManifest,
    #[error("The archive has no plugin.wasm.")]
    MissingModule,
}

/// The validated files of a plugin, keyed by file name.
#[derive(Debug, Default)]
pub struct PluginFiles(pub BTreeMap<String, Vec<u8>>);

impl PluginFiles {
    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.0.get(name).map(Vec::as_slice)
    }

    pub fn manifest(&self) -> &[u8] {
        self.get("plugin.toml").unwrap_or_default()
    }

    pub fn module(&self) -> &[u8] {
        self.get("plugin.wasm").unwrap_or_default()
    }
}

/// One file as the archive lists it, before deciding whether to keep it.
struct Entry {
    path: String,
    is_file: bool,
    is_link: bool,
    size: u64,
}

pub fn unpack(bytes: &[u8], contents: Contents) -> Result<PluginFiles, ArchiveError> {
    if bytes.len() > MAX_ARCHIVE_BYTES {
        return Err(ArchiveError::TooLarge);
    }

    let raw = if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
        unpack_zip(bytes, contents)?
    } else if bytes.starts_with(&[0x1f, 0x8b]) {
        unpack_tar_gz(bytes, contents)?
    } else {
        return Err(ArchiveError::UnknownFormat);
    };

    let files = strip_common_folder(raw, contents)?;

    if !files.0.contains_key("plugin.toml") {
        return Err(ArchiveError::MissingManifest);
    }
    if !files.0.contains_key("plugin.wasm") {
        return Err(ArchiveError::MissingModule);
    }

    Ok(files)
}

fn unpack_zip(bytes: &[u8], contents: Contents) -> Result<Vec<(String, Vec<u8>)>, ArchiveError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| ArchiveError::Corrupt)?;
    check_count(archive.len(), contents)?;

    let mut files = Vec::new();
    let mut unpacked = 0;

    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(|_| ArchiveError::Corrupt)?;
        let entry = Entry {
            path: file.name().map_err(|_| ArchiveError::Corrupt)?.into_owned(),
            is_file: file.is_file(),
            is_link: file.is_symlink(),
            size: file.size(),
        };

        if let Some(data) = take(entry, file, contents, &mut unpacked)? {
            files.push(data);
        }
    }

    Ok(files)
}

fn unpack_tar_gz(bytes: &[u8], contents: Contents) -> Result<Vec<(String, Vec<u8>)>, ArchiveError> {
    let decoder = flate2::read::GzDecoder::new(Cursor::new(bytes));
    let mut archive = tar::Archive::new(decoder.take(MAX_UNPACKED_BYTES * 2));
    let mut files = Vec::new();
    let mut unpacked = 0;
    let mut count = 0;

    for file in archive.entries().map_err(|_| ArchiveError::Corrupt)? {
        let file = file.map_err(|_| ArchiveError::Corrupt)?;
        count += 1;
        check_count(count, contents)?;

        let kind = file.header().entry_type();
        if kind.is_pax_global_extensions() || kind.is_pax_local_extensions() || kind.is_gnu_longname() {
            continue;
        }

        let path = file
            .path()
            .map_err(|_| ArchiveError::Corrupt)?
            .to_string_lossy()
            .into_owned();
        let entry = Entry {
            path,
            is_file: kind.is_file(),
            is_link: kind.is_symlink() || kind.is_hard_link(),
            size: file.header().size().map_err(|_| ArchiveError::Corrupt)?,
        };

        if let Some(data) = take(entry, file, contents, &mut unpacked)? {
            files.push(data);
        }
    }

    Ok(files)
}

fn check_count(count: usize, contents: Contents) -> Result<(), ArchiveError> {
    let limit = match contents {
        Contents::Package => MAX_PACKAGE_ENTRIES,
        Contents::Source => MAX_SOURCE_ENTRIES,
    };

    if count > limit {
        return Err(ArchiveError::TooManyEntries);
    }

    Ok(())
}

/// Check one entry's path and type, and read it when it is a file worth keeping.
fn take(
    entry: Entry,
    reader: impl Read,
    contents: Contents,
    unpacked: &mut u64,
) -> Result<Option<(String, Vec<u8>)>, ArchiveError> {
    let path = safe_path(&entry.path)?;

    if entry.is_link {
        return Err(ArchiveError::Link(entry.path));
    }
    if !entry.is_file {
        return Ok(None);
    }

    let depth = path.matches('/').count();
    let name = path.rsplit('/').next().unwrap_or_default();
    let limit = ALLOWED_FILES
        .iter()
        .find(|(allowed, _)| *allowed == name)
        .map(|(_, limit)| *limit);

    let Some(limit) = limit.filter(|_| depth <= 1) else {
        return match contents {
            Contents::Package => Err(ArchiveError::UnexpectedFile(path)),
            Contents::Source => Ok(None),
        };
    };

    if entry.size > limit {
        return Err(ArchiveError::FileTooLarge(name.to_owned()));
    }

    let mut data = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|_| ArchiveError::Corrupt)?;

    if data.len() as u64 > limit {
        return Err(ArchiveError::FileTooLarge(name.to_owned()));
    }

    *unpacked += data.len() as u64;
    if *unpacked > MAX_UNPACKED_BYTES {
        return Err(ArchiveError::TooLarge);
    }

    Ok(Some((path, data)))
}

/// Archives often wrap everything in one folder (`my-plugin/plugin.toml`), so it is unwrapped.
fn strip_common_folder(raw: Vec<(String, Vec<u8>)>, contents: Contents) -> Result<PluginFiles, ArchiveError> {
    let folders: Vec<Option<&str>> = raw
        .iter()
        .map(|(path, _)| path.split_once('/').map(|(folder, _)| folder))
        .collect();
    let wrapped = folders.first().copied().flatten();
    let shared = wrapped.is_some() && folders.iter().all(|folder| *folder == wrapped);

    let mut files = PluginFiles::default();

    for (path, data) in raw {
        let name = match path.split_once('/') {
            Some((_, name)) if shared => name.to_owned(),
            Some(_) if contents == Contents::Source => continue,
            Some(_) => return Err(ArchiveError::UnexpectedFile(path)),
            None => path,
        };

        if files.0.insert(name.clone(), data).is_some() {
            return Err(ArchiveError::Duplicate(name));
        }
    }

    Ok(files)
}

fn safe_path(raw: &str) -> Result<String, ArchiveError> {
    let unsafe_path = || ArchiveError::UnsafePath(raw.to_owned());

    if raw.starts_with('/') || raw.starts_with('\\') || raw.contains('\\') || raw.contains(':') || raw.contains('\0') {
        return Err(unsafe_path());
    }

    let parts: Vec<&str> = raw.split('/').filter(|part| !part.is_empty() && *part != ".").collect();

    if parts.contains(&"..") {
        return Err(unsafe_path());
    }

    Ok(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in files {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn tar_gz(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
        for (name, data) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder.append_data(&mut header, name, *data).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn packages_unwrap_a_shared_folder() {
        let bytes = zip(&[("callout/plugin.toml", b"x"), ("callout/plugin.wasm", b"\0asm")]);
        let files = unpack(&bytes, Contents::Package).expect("valid package");

        assert_eq!(files.manifest(), b"x");
        assert_eq!(files.module(), b"\0asm");

        let bytes = tar_gz(&[("plugin.toml", b"x"), ("plugin.wasm", b"\0asm"), ("README.md", b"hi")]);
        assert!(unpack(&bytes, Contents::Package).is_ok());
    }

    #[test]
    fn unexpected_files_reject_a_package_but_not_a_source_archive() {
        let files: &[(&str, &[u8])] = &[
            ("repo/plugin.toml", b"x"),
            ("repo/plugin.wasm", b"\0asm"),
            ("repo/src/lib.rs", b"fn main() {}"),
        ];

        assert_eq!(
            unpack(&zip(files), Contents::Package).unwrap_err(),
            ArchiveError::UnexpectedFile("repo/src/lib.rs".into())
        );

        let source = unpack(&tar_gz(files), Contents::Source).expect("source archive");
        assert_eq!(source.0.keys().collect::<Vec<_>>(), ["plugin.toml", "plugin.wasm"]);
    }

    #[test]
    fn paths_that_escape_the_folder_are_refused() {
        for path in [
            "../plugin.toml",
            "/etc/plugin.toml",
            "a/../../plugin.toml",
            "C:\\plugin.toml",
        ] {
            let bytes = zip(&[(path, b"x"), ("plugin.wasm", b"\0asm")]);
            assert!(
                matches!(unpack(&bytes, Contents::Package), Err(ArchiveError::UnsafePath(_))),
                "{path}"
            );
        }
    }

    #[test]
    fn links_and_oversized_files_are_refused() {
        let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_size(0);
        header.set_cksum();
        builder.append_link(&mut header, "plugin.toml", "/etc/passwd").unwrap();
        let bytes = builder.into_inner().unwrap().finish().unwrap();
        assert!(matches!(unpack(&bytes, Contents::Package), Err(ArchiveError::Link(_))));

        let huge = vec![b'a'; 70 * 1024];
        let bytes = zip(&[("plugin.toml", &huge), ("plugin.wasm", b"\0asm")]);
        assert_eq!(
            unpack(&bytes, Contents::Package).unwrap_err(),
            ArchiveError::FileTooLarge("plugin.toml".into())
        );
    }

    #[test]
    fn a_package_needs_a_manifest_and_a_module() {
        assert_eq!(
            unpack(&zip(&[("plugin.wasm", b"\0asm")]), Contents::Package).unwrap_err(),
            ArchiveError::MissingManifest
        );
        assert_eq!(
            unpack(&zip(&[("plugin.toml", b"x")]), Contents::Package).unwrap_err(),
            ArchiveError::MissingModule
        );
        assert_eq!(
            unpack(b"hello", Contents::Package).unwrap_err(),
            ArchiveError::UnknownFormat
        );
    }
}
