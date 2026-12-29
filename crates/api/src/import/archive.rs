//! Unpacks a tarball that nobody has vouched for.

use super::ImportError;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, BufReader, Read, Seek},
    path::{Component, Path, PathBuf},
};
use tempfile::TempDir;

const MAX_FILES: usize = 2_000;

/// The files of a tarball, by their path from the directory of `metadata.toml`.
pub struct Archive {
    files: BTreeMap<String, PathBuf>,
    _dir: TempDir,
}

impl Archive {
    /// Unpacks a `.tar`, `.tar.gz` or `.tar.zst`, whatever its file name says.
    pub fn open(path: &Path, max_bytes: u64) -> Result<Archive, ImportError> {
        let unreadable = |e: io::Error| ImportError {
            message: "This file is not a readable tarball (.tar, .tar.gz or .tar.zst).".into(),
            details: vec![e.to_string()],
        };
        let mut file = BufReader::new(File::open(path).map_err(unreadable)?);
        let mut magic = [0u8; 4];
        let n = file.read(&mut magic).map_err(unreadable)?;
        file.rewind().map_err(unreadable)?;
        let reader: Box<dyn Read> = match &magic[..n] {
            [0x1f, 0x8b, ..] => Box::new(flate2::read::MultiGzDecoder::new(file)),
            [0x28, 0xb5, 0x2f, 0xfd] => Box::new(
                ruzstd::decoding::StreamingDecoder::new(file)
                    .map_err(|e| unreadable(io::Error::other(e.to_string())))?,
            ),
            _ => Box::new(file),
        };

        let dir = tempfile::tempdir().map_err(unreadable)?;
        let mut left = max_bytes;
        let mut files = BTreeMap::new();
        for entry in tar::Archive::new(reader).entries().map_err(unreadable)? {
            let mut entry = entry.map_err(unreadable)?;
            // Links and devices are skipped, so nothing can point outside.
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let name = entry.path().map_err(unreadable)?.into_owned();
            let Some(name) = safe_name(&name) else {
                continue;
            };
            if files.len() >= MAX_FILES {
                return Err(ImportError::new(format!(
                    "The tarball has over {MAX_FILES} files."
                )));
            }
            let target = dir.path().join(files.len().to_string());
            let mut out = File::create(&target).map_err(unreadable)?;
            let copied =
                io::copy(&mut (&mut entry).take(left + 1), &mut out).map_err(unreadable)?;
            if copied > left {
                return Err(ImportError::new("The tarball is too large once unpacked."));
            }
            left -= copied;
            files.insert(name, target);
        }

        // Tarballs usually hold one folder that holds everything else.
        let root = files
            .keys()
            .filter(|k| *k == "metadata.toml" || k.ends_with("/metadata.toml"))
            .min_by_key(|k| k.matches('/').count())
            .and_then(|k| k.rsplit_once('/'))
            .map(|(dir, _)| format!("{dir}/"))
            .unwrap_or_default();
        let files = files
            .into_iter()
            .filter_map(|(k, v)| Some((k.strip_prefix(&root)?.to_owned(), v)))
            .collect();
        Ok(Archive { files, _dir: dir })
    }

    pub fn contains(&self, name: &str) -> bool {
        self.files.contains_key(name)
    }

    pub fn path(&self, name: &str) -> Option<&Path> {
        self.files.get(name).map(PathBuf::as_path)
    }

    pub fn read_text(&self, name: &str) -> Option<Result<String, ImportError>> {
        let bytes = std::fs::read(self.files.get(name)?);
        Some(match bytes.map(String::from_utf8) {
            Ok(Ok(text)) => Ok(text.trim_start_matches('\u{feff}').to_owned()),
            _ => Err(ImportError::new(format!("{name} is not UTF-8 text."))),
        })
    }

    pub fn markdown_files(&self) -> Vec<String> {
        self.files
            .keys()
            .filter(|k| {
                let k = k.to_lowercase();
                (k.ends_with(".md") || k.ends_with(".markdown")) && !k.ends_with("readme.md")
            })
            .cloned()
            .collect()
    }
}

/// The path as `a/b/c`, or `None` for one that climbs out or that a desktop
/// left behind.
fn safe_name(path: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for part in path.components() {
        match part {
            Component::Normal(p) => parts.push(p.to_str()?),
            Component::CurDir => {}
            _ => return None,
        }
    }
    let junk = parts
        .iter()
        .any(|p| *p == "__MACOSX" || p.starts_with("._") || *p == ".DS_Store");
    (!parts.is_empty() && !junk).then(|| parts.join("/"))
}

/// Joins two archive paths and resolves `.` and `..` without leaving the root.
pub fn join(dir: &str, path: &str) -> String {
    let mut parts: Vec<&str> = if path.starts_with('/') {
        Vec::new()
    } else {
        dir.split('/').filter(|p| !p.is_empty()).collect()
    };
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()),
            part => parts.push(part),
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tarball(entries: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        let mut tar = tar::Builder::new(&mut file);
        for (name, data) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            // `set_path` refuses `..`, which is exactly what has to be tested.
            header.as_gnu_mut().unwrap().name[..name.len()].copy_from_slice(name.as_bytes());
            header.set_cksum();
            tar.append(&header, *data).unwrap();
        }
        tar.finish().unwrap();
        drop(tar);
        file
    }

    #[test]
    fn finds_the_root_and_ignores_what_climbs_out() {
        let file = tarball(&[
            ("post/metadata.toml", b""),
            ("post/en.md", b"# hi"),
            ("post/._en.md", b"junk"),
            ("../evil.md", b"no"),
        ]);
        let archive = Archive::open(file.path(), 1000).unwrap();
        assert_eq!(archive.markdown_files(), ["en.md"]);
        assert!(archive.contains("metadata.toml"));
    }

    #[test]
    fn refuses_bombs() {
        let file = tarball(&[("metadata.toml", &[b' '; 4096])]);
        assert!(Archive::open(file.path(), 1000).is_err());
    }
}
