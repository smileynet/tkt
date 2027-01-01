pub mod ac_transfer;
pub mod managed;
pub mod ticket;
pub mod validate;

pub use ticket::{
    cancellation_record, corpus_index, find_parent, find_ticket, frontier,
    frontier_with_capabilities, id_width, json_string_escape, load_corpus, max_id, new_ticket_text,
    resolve_blocked_by_ref, resolve_blockers, yaml_scalar_escape, AcSelection, AgentEligibility,
    AgentEligibilityMismatch, AgentId, CorpusIndex, Env, NewTicketParams, Priority, Status, Ticket,
    TicketFile, CANCELLATION_REASONS, DEFAULT_AC_PROMPT, ENV_VALUES, FORCED_CLOSE_PREFIX,
    STATUS_VALUES, UNPROVEN_MARK,
};

use std::path::Path;

use crate::{DomainError, ErrorKind};

/// Publish complete text without replacing a destination that appears after
/// preflight. Keep staging on the same filesystem for hard-link publication.
pub fn atomic_create(path: &Path, contents: &str, executable: bool) -> anyhow::Result<()> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let staging = path.with_file_name(format!(".tkt-create-{}-{nonce}", std::process::id()));
    atomic_write(&staging, contents)?;
    let permissions: anyhow::Result<()> = {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if executable {
                std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o755)).map_err(
                    |error| {
                        anyhow::Error::new(DomainError::with_hint(
                            ErrorKind::Io,
                            format!(
                                "cannot prepare executable file {}: {}",
                                path.display(),
                                error
                            ),
                            format!("inspect permissions at {}", staging.display()),
                        ))
                    },
                )
            } else {
                Ok(())
            }
        }
        #[cfg(not(unix))]
        {
            let _ = executable;
            Ok(())
        }
    };
    let prepared =
        permissions.and_then(
            |()| match while_held(|| std::fs::hard_link(&staging, path)) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    Err(DomainError::new(
                        ErrorKind::Conflict,
                        format!(
                            "{} already exists; preserved without overwrite",
                            path.display()
                        ),
                    )
                    .into())
                }
                Err(error) => Err(DomainError::with_hint(
                    ErrorKind::Io,
                    format!("cannot write {}: {}", path.display(), error),
                    "new-file publication requires same-filesystem hard-link support".into(),
                )
                .into()),
            },
        );
    let cleanup = remove_file(&staging);
    prepared?;
    cleanup.map_err(|error| {
        DomainError::with_hint(
            ErrorKind::Io,
            format!(
                "{} was published, but staging cleanup failed: {}",
                path.display(),
                error
            ),
            format!("inspect the staging link at {}", staging.display()),
        )
    })?;
    Ok(())
}

/// Atomically write `contents` to `path`.
///
/// Writes to a sibling temp file in the same directory (same filesystem, so the
/// rename is atomic), then renames it over `path`. A reader never observes a
/// torn/half-written ticket file, and a failed or interrupted write leaves the
/// original file intact — the correct guarantee for a files-are-the-database tool.
///
/// Atomicity only: durability against power loss (fsync of file + parent dir) is
/// deliberately not attempted — ticket files are git-committed, so git is the
/// durability backstop, and avoiding fsync keeps writes fast.
///
/// On failure returns a `DomainError { kind: Io }` (exit code 2) carrying an
/// actionable hint. This is an environment condition (read-only / locked /
/// permission-denied), not a tool bug, so it is surfaced as a domain error rather
/// than an unclassified "crash".
pub fn atomic_write(path: &Path, contents: &str) -> anyhow::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));

    // A per-process, time-suffixed sibling keeps concurrent invocations from
    // colliding while retaining the same-filesystem rename guarantee.
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "ticket".to_string());
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp_path = dir.join(format!(
        ".{file_name}.tmp.{}.{}",
        std::process::id(),
        unique
    ));

    if let Err(e) = std::fs::write(&tmp_path, contents) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(io_error(path, &e));
    }

    if let Err(e) = rename(&tmp_path, path) {
        // Best-effort cleanup of the temp file; report the original cause.
        let _ = std::fs::remove_file(&tmp_path);
        return Err(io_error(path, &e));
    }

    Ok(())
}

/// Rename, waiting out programs that briefly hold a file.
pub(crate) fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    while_held(|| std::fs::rename(from, to))
}

/// Remove a file, waiting out programs that briefly hold it.
pub(crate) fn remove_file(path: &Path) -> std::io::Result<()> {
    while_held(|| std::fs::remove_file(path))
}

/// Virus scanners and indexers open files just after they change, and Windows refuses to
/// replace, link or remove them meanwhile.
fn while_held(action: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    const ACCESS_DENIED: i32 = 5;
    const SHARING_VIOLATION: i32 = 32;
    let mut wait = std::time::Duration::from_millis(10);
    loop {
        match action() {
            Err(e)
                if cfg!(windows)
                    && matches!(e.raw_os_error(), Some(ACCESS_DENIED | SHARING_VIOLATION))
                    && wait.as_millis() < 1000 =>
            {
                std::thread::sleep(wait);
                wait *= 2;
            }
            result => return result,
        }
    }
}

/// Build the actionable `DomainError { Io }` for a failed ticket write.
fn io_error(path: &Path, source: &std::io::Error) -> anyhow::Error {
    DomainError::with_hint(
        ErrorKind::Io,
        format!("cannot write {}: {}", path.display(), source),
        format!(
            "the file may be read-only, locked by another process, or on a \
             read-only worktree — e.g. `chmod +w {}`",
            path.display()
        ),
    )
    .into()
}

/// Extract the byte range of the acceptance criteria section content from a ticket body.
/// Returns the range starting after the `## Acceptance criteria` heading line,
/// ending at the next `## ` heading or EOF. Returns None if no AC section exists.
pub fn ac_section_range(body: &str) -> Option<std::ops::Range<usize>> {
    ac_transfer::section_range(body)
}

pub fn resolution_section_range(body: &str) -> Option<std::ops::Range<usize>> {
    ac_transfer::section_range_named(body, "## Resolution")
}

pub(crate) fn note_suffix(body: &str) -> Option<&str> {
    ac_transfer::note_suffix(body)
}

#[cfg(test)]
mod tests {
    use super::atomic_write;
    use std::path::PathBuf;

    fn test_dir(label: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("tkt-{label}-{}.{}", std::process::id(), nonce));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rename_replaces_an_existing_file() {
        let dir = test_dir("rename-overwrite");
        let source = dir.join("source");
        let destination = dir.join("destination");
        std::fs::write(&source, "new").unwrap();
        std::fs::write(&destination, "old").unwrap();

        std::fs::rename(&source, &destination).unwrap();

        assert_eq!(std::fs::read_to_string(&destination).unwrap(), "new");
        assert!(!source.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn atomic_write_replaces_existing_file_without_leftover_temp() {
        let dir = test_dir("atomic-write");
        let destination = dir.join("ticket.md");
        std::fs::write(&destination, "old").unwrap();

        atomic_write(&destination, "new").unwrap();

        assert_eq!(std::fs::read_to_string(&destination).unwrap(), "new");
        let temp_prefix = ".ticket.md.tmp.";
        let has_temp = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().starts_with(temp_prefix));
        assert!(
            !has_temp,
            "successful atomic writes clean up their temp file"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn removal_waits_for_a_briefly_held_file() {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("staged");
        std::fs::write(&path, "x").unwrap();
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&path)
            .unwrap();
        assert!(std::fs::remove_file(&path).is_err());
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            drop(held);
        });
        super::remove_file(&path).unwrap();
        release.join().unwrap();
        assert!(!path.exists());
    }

    #[test]
    #[cfg(windows)]
    fn atomic_write_waits_for_a_briefly_held_file_but_not_forever() {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ticket.md");
        std::fs::write(&path, "old").unwrap();
        let hold = || {
            std::fs::OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ)
                .open(&path)
                .unwrap()
        };

        let held = hold();
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            drop(held);
        });
        atomic_write(&path, "new").unwrap();
        release.join().unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");

        let held = hold();
        assert!(atomic_write(&path, "refused").is_err());
        drop(held);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    #[cfg(windows)]
    fn new_file_publication_errors_keep_the_io_domain_kind() {
        use super::{atomic_create, DomainError, ErrorKind};
        let dir = tempfile::tempdir().unwrap();
        let error =
            atomic_create(&dir.path().join("invalid?.md"), "complete text", false).unwrap_err();
        let domain = error
            .downcast_ref::<DomainError>()
            .expect("publication failures must remain structured I/O errors");
        assert_eq!(domain.kind, ErrorKind::Io);
        assert!(domain.message.contains("invalid?.md"));
        assert!(domain.hint.is_some());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
