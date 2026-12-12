//! Integration observation is separate from the branch receiving ticket commits.
use crate::{config::ProjectConfig, effects::Mode, git, transaction::GitTransaction};
use anyhow::{bail, Result};
use std::path::Path;

pub fn authority(txn: &GitTransaction, cfg: &ProjectConfig) -> Result<String> {
    let remotes = git::git(&txn.repo, &["remote"])?;
    let remote = if !cfg.allocation_remote.is_empty() {
        cfg.allocation_remote.as_str()
    } else if remotes.lines().count() == 1 {
        remotes.as_str()
    } else {
        bail!("multiple remotes: set allocation.remote to the shared ticket authority")
    };
    if remote.starts_with('-') || !remotes.lines().any(|r| r == remote) {
        bail!("allocation.remote must name a configured Git remote");
    }
    Ok(remote.to_owned())
}

fn read_names(repo: &Path, remote: &str, reference: String) -> Result<Vec<String>> {
    git::remote_ticket_names(
        repo,
        &git::Upstream {
            remote: remote.to_string(),
            reference,
        },
    )
}

pub fn integration_names(txn: &GitTransaction, cfg: &ProjectConfig) -> Result<Vec<String>> {
    let repo = &txn.repo;
    let remote = authority(txn, cfg)?;
    let branch = &cfg.allocation_branch;
    let source = if branch.is_empty() {
        "HEAD".to_string()
    } else {
        let name = format!("refs/heads/{branch}");
        git::git(repo, &["check-ref-format", &name])?;
        name
    };
    // Explicit refspec also works in single-branch clones. Never merge into HEAD.
    let cached = format!("refs/tkt/integration/{remote}/{source}");
    if matches!(Mode::current(), Mode::Preview) {
        return read_names(repo, &remote, cached).or_else(|_| {
            read_names(
                repo,
                &remote,
                format!(
                    "refs/remotes/{remote}/{}",
                    if branch.is_empty() { "HEAD" } else { branch }
                ),
            )
        });
    }
    let refresh = |source: &str| {
        git::git(
            repo,
            &[
                "fetch",
                "-q",
                "--no-tags",
                "--no-write-fetch-head",
                &remote,
                &format!("+{source}:{cached}"),
            ],
        )
    };
    if let Err(error) = refresh(&source) {
        // Bare repositories can advertise a dangling HEAD after their first main push.
        // Never fall back on transport errors or an explicit branch selection.
        if !branch.is_empty() || !git::git(repo, &["ls-remote", &remote, "HEAD"])?.is_empty() {
            return Err(error);
        }
        refresh("refs/heads/main")?;
    }
    read_names(repo, &remote, cached)
}
