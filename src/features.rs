//! Project opt-in is a committed policy, never a command line from the repository.
use crate::{git, DomainError, ErrorKind};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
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

const APP: &str = "smileynet.feature-register";

/// The protocol decides, not Feat's version: a new release that keeps it must keep working.
fn compatible(cap: &Value) -> bool {
    cap["application"] == APP
        && cap["protocol"] == 1
        && cap["register_schema"] == 2
        && cap["ok"] == true
        && cap["cli"]["commands"].as_array().is_some_and(|commands| {
            [
                "bridge", "gate", "ticket", "snapshot", "bugbash", "validate", "impact",
            ]
            .iter()
            .all(|name| commands.iter().any(|c| c["name"] == *name))
        })
}

fn verified(repo: &Path, path: &Path) -> Result<String> {
    let state = dirs::home_dir()
        .context("Missing home")?
        .join(".local/share/feat");
    ensure!(
        !state.join("updating").try_exists()?,
        "Feat installation incomplete"
    );
    ensure!(
        path.is_absolute() && path.is_file() && !path.is_symlink(),
        "Expected installed feat-cli at {}",
        path.display()
    );
    let actual = path.canonicalize()?;
    ensure!(
        !actual.starts_with(repo.canonicalize()?),
        "Use a trusted feat-cli outside the checkout"
    );
    let records: Vec<Value> = serde_json::from_slice(
        &std::fs::read(state.join("providers.json"))
            .context("Use the Feat installer to register feat-cli")?,
    )?;
    let digest = format!("{:x}", Sha256::digest(std::fs::read(path)?));
    ensure!(
        records.iter().any(|r| r["sha256"] == digest
            && r["path"]
                .as_str()
                .is_some_and(|p| Path::new(p).canonicalize().ok().as_ref() == Some(&actual))),
        "Unregistered or changed feat-cli"
    );
    Ok(digest)
}

fn provider(repo: &Path) -> Result<(PathBuf, String)> {
    let output = Command::new("git")
        .current_dir(repo)
        .args([
            "config",
            "--local",
            "--no-includes",
            "-z",
            "--get-regexp",
            "^tkt\\.(ftrpath|featpath)$",
        ])
        .output()?;
    let path = match output.status.code() {
        Some(1) => std::env::current_exe()?
            .with_file_name(format!("feat-cli{}", std::env::consts::EXE_SUFFIX)),
        Some(0) => {
            let text = String::from_utf8(output.stdout)?;
            let mut entries = text.split_terminator('\0');
            let value = entries
                .next()
                .and_then(|r| r.strip_prefix("tkt.featpath\n"))
                .context("Migrate tkt.ftrPath to one absolute tkt.featPath")?;
            ensure!(entries.next().is_none(), "Conflicting Feat paths");
            PathBuf::from(value)
        }
        _ => anyhow::bail!("Cannot read local Feat configuration"),
    };
    let sha = verified(repo, &path)?;
    let cap = request(repo, &path, &["capabilities", "-o", "json"])?;
    ensure!(compatible(&cap), "Incompatible Feat provider");
    ensure!(
        verified(repo, &path)? == sha,
        "Provider changed during verification"
    );
    Ok((path, sha))
}

pub fn resolve() -> Result<i32> {
    let (path, sha) = provider(&git::repo_root_cwd()?)?;
    println!(
        "{}",
        json!({"application":APP,"path":path,"sha256":sha,"protocol":1})
    );
    Ok(0)
}

fn request(repo: &Path, path: &Path, args: &[&str]) -> Result<Value> {
    let mut child = Command::new(path)
        .current_dir(repo)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("Could not launch feat")?;
    let stdout = child.stdout.take().context("Missing feat output pipe")?;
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
            anyhow::bail!("feat timed out")
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    while !reader.is_finished() {
        ensure!(
            start.elapsed() < Duration::from_secs(15),
            "feat output timed out"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let bytes = reader
        .join()
        .map_err(|_| anyhow::anyhow!("Reading feat output failed"))??;
    ensure!(bytes.len() <= 1_048_576, "feat response too large");
    let reply: Value = serde_json::from_slice(&bytes).context("Invalid feat JSON")?;
    ensure!(
        status.success()
            || (status.code() == Some(3)
                && reply["data"]["outcome"] == "hold"
                && reply["ok"] == false),
        "{}",
        reply["error"].as_str().unwrap_or("Feat failed")
    );
    Ok(reply)
}

fn invoke(repo: &Path, event: &str, id: &str, title: &str, head: &str) -> Result<Value> {
    let (path, sha) = provider(repo)?;
    let reply = request(
        repo,
        &path,
        &[
            "bridge", event, "--id", id, "--head", head, "--title", title, "-o", "json",
        ],
    )?;
    ensure!(
        verified(repo, &path)? == sha,
        "Provider changed during bridge"
    );
    let data = &reply["data"];
    ensure!(
        reply["version"] == 1
            && reply["dry_run"] == false
            && data["protocol"] == 1
            && data["ticket"] == id
            && data["event"] == event
            && data["head"] == head,
        "Invalid feat response: {}",
        reply["error"]
            .as_str()
            .unwrap_or("check installed version and policy")
    );
    ensure!(
        data["application"] == APP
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
        format!("Inspect feat ticket {id} and the committed feature policy; resolve scope and verification before retrying.")))?;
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

#[cfg(test)]
mod compatibility_tests {
    use super::*;

    #[test]
    fn any_release_with_the_same_protocol_is_compatible() {
        let commands: Vec<Value> = [
            "bridge", "gate", "ticket", "snapshot", "bugbash", "validate", "impact",
        ]
        .iter()
        .map(|name| json!({"name": name}))
        .collect();
        let cap = |release: &str| {
            json!({"application": APP, "protocol": 1, "register_schema": 2, "ok": true,
                "release": release, "cli": {"commands": commands}})
        };
        for release in ["0.7.1", "0.8.0", "1.0.0"] {
            assert!(compatible(&cap(release)), "{release}");
        }
        for (key, value) in [
            ("application", json!("other")),
            ("protocol", json!(2)),
            ("register_schema", json!(3)),
            ("ok", json!(false)),
            ("cli", json!({"commands": &commands[1..]})),
        ] {
            let mut changed = cap("0.8.0");
            changed[key] = value;
            assert!(!compatible(&changed), "{key}");
        }
    }
}
