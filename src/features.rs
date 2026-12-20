//! Project opt-in is a committed policy, never a command line from the repository.
use crate::{git, DomainError, ErrorKind};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const POLICY: &str = ".features/policy.json";

pub fn enabled(repo: &Path) -> Result<bool> {
    if repo.join(POLICY).symlink_metadata().is_ok() {
        return Ok(true);
    }
    // Deleting or staging removal of a required policy must not bypass close.
    if git::git(repo, &["rev-parse", "--verify", "HEAD"]).is_err() {
        return Ok(false);
    }
    Ok(!git::git(repo, &["ls-tree", "HEAD", "--", POLICY])?.is_empty())
}

fn executable(repo: &Path) -> Result<PathBuf> {
    let configured = git::git(
        repo,
        &[
            "config",
            "--local",
            "--no-includes",
            "--get-all",
            "tkt.ftrPath",
        ],
    );
    let path = match configured {
        Ok(path) => {
            ensure!(path.lines().count() == 1, "Set one local tkt.ftrPath");
            PathBuf::from(path)
        }
        Err(_) => {
            std::env::current_exe()?.with_file_name(format!("ftr{}", std::env::consts::EXE_SUFFIX))
        }
    };
    ensure!(path.is_absolute(), "tkt.ftrPath must be absolute");
    let path = path.canonicalize().context(
        "Install ftr beside tkt or set git config --local tkt.ftrPath to its absolute path",
    )?;
    ensure!(
        !path.starts_with(repo.canonicalize()?) && path.is_file(),
        "Use a trusted ftr outside the checkout"
    );
    Ok(path)
}

fn invoke(repo: &Path, event: &str, id: &str, title: &str, head: &str) -> Result<Value> {
    let mut child = Command::new(executable(repo)?)
        .current_dir(repo)
        .args([
            "bridge", event, "--id", id, "--head", head, "--title", title, "-o", "json",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("Could not launch ftr")?;
    let stdout = child.stdout.take().context("Missing ftr output pipe")?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout
            .take(1_048_577)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(15) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("ftr timed out")
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    while !reader.is_finished() {
        ensure!(
            start.elapsed() < Duration::from_secs(15),
            "ftr output timed out"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let bytes = reader
        .join()
        .map_err(|_| anyhow::anyhow!("Reading ftr output failed"))??;
    ensure!(bytes.len() <= 1_048_576, "ftr response too large");
    let reply: Value = serde_json::from_slice(&bytes).context("Invalid ftr JSON")?;
    let data = &reply["data"];
    ensure!(
        reply["version"] == 1
            && reply["dry_run"] == false
            && data["protocol"] == 1
            && data["ticket"] == id
            && data["event"] == event
            && data["head"] == head,
        "Invalid ftr response: {}",
        reply["error"]
            .as_str()
            .unwrap_or("check installed version and policy")
    );
    ensure!(
        status.success()
            && reply["ok"] == true
            && data["outcome"] == if event == "close" { "pass" } else { "inspect" },
        "{}",
        data["message"]
            .as_str()
            .unwrap_or("Feature gate denied closure")
    );
    Ok(data.clone())
}

pub fn advice(repo: &Path, event: &str, id: &str, title: &str) -> Option<Value> {
    if !enabled(repo).unwrap_or(false) {
        return None;
    }
    let result = git::git(repo, &["rev-parse", "HEAD"])
        .and_then(|head| invoke(repo, event, id, title, &head));
    let info = result
        .unwrap_or_else(|e| json!({"message":format!("Feature guidance unavailable: {e:#}")}));
    if !crate::commands::common::is_json_output() && !crate::commands::common::is_quiet() {
        eprintln!(
            "{}",
            info["message"]
                .as_str()
                .unwrap_or("Inspect feature mappings")
        );
    }
    Some(info)
}

pub fn check(repo: &Path, id: &str, title: &str) -> Result<Option<(String, String)>> {
    if !enabled(repo)? {
        return Ok(None);
    }
    let head = git::git(repo, &["rev-parse", "HEAD"])?;
    let data=invoke(repo,"close",id,title,&head).map_err(|e|DomainError::with_hint(
        ErrorKind::GateFailed,format!("Feature gate blocked {id}: {e:#}"),
        format!("Inspect ftr ticket {id} and the committed feature policy; resolve scope and verification before retrying.")))?;
    ensure!(
        git::git(repo, &["rev-parse", "HEAD"])? == head,
        "HEAD changed during feature validation; retry"
    );
    let receipt = data["receipt"]
        .as_str()
        .context("Missing feature gate receipt")?;
    ensure!(
        receipt.len() == 64 && receipt.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid gate receipt"
    );
    Ok(Some((
        format!("Feature verification {receipt} at {head}"),
        head,
    )))
}
