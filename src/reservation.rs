//! A fast-forward-only Git branch serializes allocations across checkouts.
//! Every record has a unique request key, even for identical simultaneous inputs.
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
    git(
        repo,
        &[
            "fetch",
            "-q",
            "--no-tags",
            "--no-write-fetch-head",
            remote,
            &format!("{LEDGER}:{CACHE}"),
        ],
    )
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

fn append(repo: &Path, remote: &str, parent: Option<&str>, row: &Value) -> Result<()> {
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
        result = json!({"schema":"tkt-allocation-1","high":high,"init":true,"remote":remote,"preview":preview()});
        if !preview() {
            ensure!(
                git(&txn.repo, &["ls-remote", "--heads", &remote, LEDGER])?.is_empty(),
                "ledger already exists"
            );
            append(&txn.repo, &remote, None, &result)?;
        }
    } else if let Some(key) = abandon {
        ensure!(
            result["request"].as_str() == Some(key),
            "request does not match pending reservation"
        );
        if !preview() {
            fs::remove_file(&path)?;
        }
        result = json!({"abandoned":key,"preview":preview(),"recycled":false});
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
    count: usize,
    input: &Value,
) -> Result<u64> {
    let cfg = ProjectConfig::load(&txn.dir);
    let observed = core::max_id(names);
    let count = u64::try_from(count)?;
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
        core::atomic_create(&path, &data.to_string(), false)?;
        key
    };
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
        let row = json!({"schema":"tkt-allocation-1","request":key,"digest":digest,"high":high,"count":count});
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

pub fn complete(txn: &GitTransaction) -> Result<()> {
    if let Some(key) = txn.reservation.borrow().as_ref() {
        let path = pending(&txn.repo)?;
        let data: Value = serde_json::from_slice(&fs::read(&path)?)?;
        ensure!(data["request"] == *key, "reservation journal changed");
        fs::remove_file(path)?;
    }
    Ok(())
}
