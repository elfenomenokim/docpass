//! A new file appears complete under a free name, or not at all.
use crate::{Halt, text, unreadable};
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// Where the copy goes: the same name in another folder, or a new name beside the source.
pub fn target(source: &Path, out: Option<&Path>, word: &str) -> Result<PathBuf, Halt> {
    let beside = match source.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let dir = out.unwrap_or(beside);
    if !dir.is_dir() {
        return Err(Halt::Refused(text::no_folder(dir.display())));
    }
    let name = source.file_name().ok_or_else(|| unreadable(text::why_no_name()))?;
    let same = dir.canonicalize().map_err(unreadable)? == beside.canonicalize().map_err(unreadable)?;
    let target = if same {
        let mut new = source.file_stem().unwrap_or(name).to_os_string();
        new.push(word);
        if let Some(ext) = source.extension() {
            new.push(".");
            new.push(ext);
        }
        dir.join(new)
    } else {
        dir.join(name)
    };
    if target.symlink_metadata().is_ok() {
        return Err(taken(&target));
    }
    Ok(target)
}

fn taken(target: &Path) -> Halt {
    Halt::Refused(text::taken(target.display()))
}

fn new_file(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

struct Temporary(PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub fn put(source: &Path, target: &Path, bytes: &[u8]) -> Result<(), Halt> {
    let failed = |e: std::io::Error| Halt::Refused(text::write_failed(e));
    let dir = target.parent().ok_or_else(|| unreadable(text::why_no_folder()))?;
    let ready = Temporary(dir.join(format!(
        ".docpass-{}-{:016x}.tmp",
        std::process::id(),
        rand::random::<u64>()
    )));
    let mut file = new_file(&ready.0).map_err(failed)?;
    file.write_all(bytes).and_then(|()| file.sync_all()).map_err(failed)?;
    drop(file);
    // The copy is as private as its source; a share that keeps no modes is left as it is.
    if let Ok(meta) = source.metadata() {
        let _ = std::fs::set_permissions(&ready.0, meta.permissions());
    }
    take_name(&ready.0, target).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            taken(target)
        } else {
            failed(e)
        }
    })
}

/// Our SMB share has neither an exclusive rename nor hard links, but it creates a name only once: take the name with an
/// empty file of our own, then move the complete file onto it.
fn take_name(ready: &Path, target: &Path) -> std::io::Result<()> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        use rustix::io::Errno;
        match renameat_with(CWD, ready, CWD, target, RenameFlags::NOREPLACE) {
            Ok(()) => return Ok(()),
            // NOTSUP and OPNOTSUPP are one number on Linux and two on macOS.
            Err(e) if [Errno::NOTSUP, Errno::OPNOTSUPP, Errno::INVAL, Errno::NOSYS, Errno::PERM].contains(&e) => {}
            Err(error) => return Err(error.into()),
        }
    }
    name_first(ready, target)
}

fn name_first(ready: &Path, target: &Path) -> std::io::Result<()> {
    drop(new_file(target)?);
    std::fs::rename(ready, target).inspect_err(|_| {
        if std::fs::metadata(target).is_ok_and(|m| m.len() == 0) {
            let _ = std::fs::remove_file(target);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_taken_once_with_and_without_exclusive_rename() {
        let dir = tempfile::tempdir().unwrap();
        for (n, take) in [take_name, name_first].into_iter().enumerate() {
            let (ready, target) = (dir.path().join("ready"), dir.path().join(format!("t{n}")));
            std::fs::write(&ready, b"complete").unwrap();
            take(&ready, &target).unwrap();
            assert_eq!(std::fs::read(&target).unwrap(), b"complete");
            std::fs::write(&ready, b"second").unwrap();
            let error = take(&ready, &target).unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
            assert_eq!(std::fs::read(&target).unwrap(), b"complete");
        }
    }

    #[test]
    fn a_failed_move_leaves_no_empty_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("t");
        assert!(name_first(&dir.path().join("absent"), &target).is_err());
        assert!(!target.exists());
    }
}
