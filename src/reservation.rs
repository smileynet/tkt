//! A fast-forward-only Git branch serializes allocations across checkouts.
//! Every record has a unique request key, even for identical simultaneous inputs.
use crate::effects::{FileEffect, FilePlan};
use crate::{
    allocation::authority, config::ProjectConfig, core, effects::Mode, git::git,
    transaction::GitTransaction,
};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    fs,
    hash::{BuildHasher, RandomState},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

const LEDGER: &str = "refs/heads/tkt/allocations";
const CACHE: &str = "refs/tkt/reservation-tip";
const RETRIES: usize = 32;

fn preview() -> bool {
    matches!(Mode::current(), Mode::Preview)
}

fn metadata(repo: &Path, name: &str) -> Result<PathBuf> {
    Ok(repo.join(git(repo, &["rev-parse", "--git-path", name])?))
}

fn pending(repo: &Path) -> Result<PathBuf> {
    metadata(repo, "tkt-reservation.json")
}

fn fingerprint(repo: &Path, data: &[u8]) -> Result<String> {
    let mut process = Command::new("git")
        .current_dir(repo)
        .args(["hash-object", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let input = process.stdin.take().unwrap().write_all(data);
    let result = process.wait_with_output()?;
    input?;
    ensure!(result.status.success(), "could not fingerprint allocation");
    Ok(String::from_utf8(result.stdout)?.trim().to_owned())
}

fn request_key() -> String {
    let seed = (std::process::id(), std::time::SystemTime::now());
    format!(
        "{:016x}{:016x}",
        RandomState::new().hash_one(seed),
        RandomState::new().hash_one(seed)
    )
}

fn tip(repo: &Path, remote: &str) -> Result<String> {
    refresh(repo, remote, &format!("{LEDGER}:{CACHE}"))
        .context("reservation ledger unavailable; check authority and initialization")?;
    git(repo, &["rev-parse", CACHE])
}

fn record(repo: &Path, sha: &str) -> Result<Value> {
    let data: Value = serde_json::from_str(&git(repo, &["show", "-s", "--format=%B", sha])?)?;
    ensure!(
        data["schema"] == "tkt-allocation-1" && data["high"].is_u64(),
        "invalid allocation ledger"
    );
    Ok(data)
}

pub(crate) enum RefPlan<'a> {
    Refresh {
        repo: &'a Path,
        remote: &'a str,
        spec: &'a str,
    },
    Append {
        repo: &'a Path,
        remote: &'a str,
        parent: Option<&'a str>,
        row: &'a Value,
    },
}
impl RefPlan<'_> {
    pub fn summary(&self) -> crate::effects::EffectSummary {
        let (operation, repo) = match self {
            Self::Refresh { repo, .. } => ("refresh-ticket-refs", repo),
            Self::Append { repo, .. } => ("append-ticket-reservation", repo),
        };
        crate::effects::EffectSummary {
            operation,
            paths: vec![repo.to_path_buf()],
            unresolved: true,
        }
    }
    pub fn apply(self) -> Result<()> {
        match self {
            Self::Refresh { repo, remote, spec } => {
                git(
                    repo,
                    &[
                        "fetch",
                        "-q",
                        "--no-tags",
                        "--no-write-fetch-head",
                        remote,
                        spec,
                    ],
                )?;
                Ok(())
            }
            Self::Append {
                repo,
                remote,
                parent,
                row,
            } => append_apply(repo, remote, parent, row),
        }
    }
}
pub fn refresh(repo: &Path, remote: &str, spec: &str) -> Result<()> {
    crate::effects::Phase::TicketRefs(RefPlan::Refresh { repo, remote, spec })
        .execute(Mode::current())?;
    Ok(())
}
fn append(repo: &Path, remote: &str, parent: Option<&str>, row: &Value) -> Result<()> {
    crate::effects::Phase::TicketRefs(RefPlan::Append {
        repo,
        remote,
        parent,
        row,
    })
    .execute(Mode::current())?;
    Ok(())
}
fn append_apply(repo: &Path, remote: &str, parent: Option<&str>, row: &Value) -> Result<()> {
    let tree = git(repo, &["mktree"])?;
    let msg = row.to_string();
    let mut args = vec!["commit-tree", &tree, "-m", &msg];
    if let Some(sha) = parent {
        args.extend(["-p", sha]);
    }
    let commit = git(repo, &args)?;
    git(repo, &["push", "-q", remote, &format!("{commit}:{LEDGER}")])?;
    Ok(())
}

fn check_remote(repo: &Path, remote: &str) -> Result<()> {
    ensure!(
        git(repo, &["remote", "get-url", "--push", "--all", remote])?
            == git(repo, &["remote", "get-url", remote])?,
        "ledger requires one matching fetch and push URL"
    );
    Ok(())
}

pub fn message(txn: &GitTransaction, original: &str) -> String {
    match txn.reservation.borrow().as_deref() {
        Some(key) => format!("{original}\n\nTkt-Reservation: {key}"),
        None => original.to_owned(),
    }
}

pub fn resume_import(txn: &GitTransaction, commit: &str) -> Result<()> {
    let key = git(
        &txn.repo,
        &[
            "show",
            "-s",
            "--format=%(trailers:key=Tkt-Reservation,valueonly)",
            commit,
        ],
    )?;
    if !key.is_empty() && pending(&txn.repo)?.try_exists()? {
        *txn.reservation.borrow_mut() = Some(key);
        complete(txn)?;
    }
    Ok(())
}

pub fn manage(init: Option<u64>, abandon: Option<&str>) -> Result<i32> {
    let dir = crate::commands::common::tickets_dir()?;
    let mut txn = GitTransaction::new_unfetched(&dir)?;
    let path = pending(&txn.repo)?;
    let mut result = if path.try_exists()? {
        serde_json::from_slice(&fs::read(&path)?)?
    } else {
        json!({"pending":false})
    };
    if let Some(floor) = init {
        ensure!(
            txn.remote,
            "ledger initialization requires a remote and enabled pushes"
        );
        let cfg = ProjectConfig::load(&dir);
        let remote = authority(&txn, &cfg)?;
        check_remote(&txn.repo, &remote)?;
        txn.fetch()?;
        let high = core::max_id(&txn.scan_names()?).max(floor);
        result = json!({"schema":"tkt-allocation-1","high":high,"init":true,"remote":remote,"dry_run":preview()});
        if !preview() {
            ensure!(
                git(&txn.repo, &["ls-remote", "--heads", &remote, LEDGER])?.is_empty(),
                "ledger already exists"
            );
        }
        append(&txn.repo, &remote, None, &result)?;
    } else if let Some(key) = abandon {
        ensure!(
            result["request"].as_str() == Some(key),
            "request does not match pending reservation"
        );
        let text = fs::read_to_string(&path)?;
        ensure!(
            serde_json::from_str::<Value>(&text)? == result,
            "journal changed"
        );
        FilePlan(vec![FileEffect::RemoveOwned { path, text }]).execute(Mode::current())?;
        result = json!({"abandoned":key,"dry_run":preview(),"recycled":false});
    }
    println!("{result}");
    Ok(0)
}

fn accepted(repo: &Path, head: &str, key: &str, digest: &str, count: u64) -> Result<Option<u64>> {
    let sha = git(
        repo,
        &[
            "log",
            "-1",
            "--format=%H",
            "--fixed-strings",
            &format!("--grep={key}"),
            head,
        ],
    )?;
    if sha.is_empty() {
        return Ok(None);
    }
    let row = record(repo, &sha)?;
    ensure!(
        row["request"] == key && row["digest"] == digest && row["count"] == count,
        "reservation identity mismatch"
    );
    Ok(Some(
        row["high"]
            .as_u64()
            .unwrap()
            .checked_sub(count - 1)
            .context("invalid reservation range")?,
    ))
}

pub fn allocate(
    txn: &GitTransaction,
    names: &[String],
    slugs: &[String],
    input: &Value,
) -> Result<u64> {
    let cfg = ProjectConfig::load(&txn.dir);
    let observed = core::max_id(names);
    let count = u64::try_from(slugs.len())?;
    ensure!(count > 0, "empty reservation");
    observed
        .checked_add(count)
        .context("ticket ID range exhausted")?;
    if preview() {
        return Ok(observed + 1);
    }
    let path = pending(&txn.repo)?;
    if cfg.allocation_mode == "observe" {
        ensure!(
            !path.try_exists()?,
            "reservation pending; inspect tkt allocation before changing mode"
        );
        return Ok(observed + 1);
    }
    ensure!(
        txn.remote,
        "reserve mode requires publication; use tkt draft for offline work"
    );
    let remote = authority(txn, &cfg)?;
    let repo = &txn.repo;
    let branch = git(repo, &["symbolic-ref", "HEAD"])?;
    ensure!(
        !txn.upstream
            .as_ref()
            .is_some_and(|u| u.reference == format!("{}/tkt/allocations", u.remote))
            && branch != LEDGER,
        "ledger branch cannot hold tickets"
    );
    let digest = fingerprint(repo, &serde_json::to_vec(input)?)?;
    let url = fingerprint(repo, git(repo, &["remote", "get-url", &remote])?.as_bytes())?;
    check_remote(repo, &remote)?;
    let mut head = tip(repo, &remote)?;
    let key = if path.try_exists()? {
        let old: Value = serde_json::from_slice(&fs::read(&path)?)?;
        ensure!(
            old["digest"] == digest
                && old["branch"] == branch
                && old["authority"] == url
                && old["count"] == count,
            "another allocation is pending; inspect tkt allocation and resume the original request"
        );
        old["request"]
            .as_str()
            .context("invalid reservation journal")?
            .to_owned()
    } else {
        let key = request_key();
        let data =
            json!({"request":key,"digest":digest,"branch":branch,"authority":url,"count":count});
        FilePlan(vec![FileEffect::CreateNoClobber {
            path: path.clone(),
            text: data.to_string(),
            executable: false,
        }])
        .execute(Mode::current())?;
        key
    };
    let identities = slugs
        .iter()
        .map(|s| fingerprint(repo, s.as_bytes()))
        .collect::<Result<Vec<_>>>()?;
    for attempt in 0..=RETRIES {
        if let Some(start) = accepted(repo, &head, &key, &digest, count)? {
            return bind(txn, names, start, count, &key);
        }
        ensure!(
            attempt < RETRIES,
            "reservation contention; rerun the same request"
        );
        let last = record(repo, &head)?["high"].as_u64().unwrap().max(observed);
        let high = last
            .checked_add(count)
            .context("ticket ID range exhausted")?;
        let row = json!({"schema":"tkt-allocation-1","request":key,"digest":digest,"high":high,"count":count,"identities":identities});
        match append(repo, &remote, Some(&head), &row) {
            Ok(()) => return bind(txn, names, last + 1, count, &key),
            Err(error) => {
                let fresh =
                    tip(repo, &remote).context("uncertain reservation; retry the same request")?;
                if fresh == head {
                    return Err(error.context("ledger write refused; inspect tkt allocation"));
                }
                head = fresh;
                std::thread::sleep(Duration::from_millis(
                    RandomState::new().hash_one(attempt) % ((attempt as u64 + 1) * 18),
                ));
            }
        }
    }
    unreachable!()
}

fn bind(txn: &GitTransaction, names: &[String], start: u64, count: u64, key: &str) -> Result<u64> {
    ensure!(!names.iter().any(|name|name.split_once('-').and_then(|(id,_)|id.parse::<u64>().ok()).is_some_and(|id|id>=start && id-start<count)),
      "reserved range already has local or published tickets; inspect git status and tkt allocation, finish publication before clearing {key}");
    *txn.reservation.borrow_mut() = Some(key.to_owned());
    Ok(start)
}

pub fn draft(slug: &str, body: &str) -> Result<i32> {
    core::validate::validate_slug(slug).map_err(anyhow::Error::msg)?;
    ensure!(!body.trim().is_empty(), "draft needs a body");
    let repo = crate::git::repo_root_cwd()?;
    let path = metadata(&repo, &format!("tkt-draft-{slug}.md"))?;
    FilePlan(vec![FileEffect::CreateNoClobber {
        path: path.clone(),
        text: body.into(),
        executable: false,
    }])
    .execute(Mode::current())?;
    println!(
        "{}",
        json!({"ok":true,"path":path,"slug":slug,"dry_run":preview(),"numbered":false})
    );
    Ok(0)
}

static PUBLISHED: std::sync::OnceLock<String> = std::sync::OnceLock::new();
pub fn published() -> Option<Value> {
    PUBLISHED
        .get()
        .map(|key| json!({"state":"published","request":key}))
}
pub fn with_receipt(mut data: Value) -> Value {
    if let Some(value) = published() {
        data["allocation"] = value;
    }
    data
}

pub fn complete(txn: &GitTransaction) -> Result<()> {
    if let Some(key) = txn.reservation.borrow().as_ref() {
        let path = pending(&txn.repo)?;
        let text = fs::read_to_string(&path)?;
        let data: Value = serde_json::from_str(&text)?;
        ensure!(data["request"] == *key, "reservation journal changed");
        FilePlan(vec![FileEffect::RemoveOwned { path, text }]).execute(Mode::current())?;
        let _ = PUBLISHED.set(key.clone());
    }
    Ok(())
}
