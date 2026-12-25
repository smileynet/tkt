//! Shared helpers for command implementations.

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::git;

/// Bail with a domain error (exit code 1 or 2 depending on kind).
/// Usage:
///   domain_bail!(NotFound, "ticket {} not found", id)
///   domain_bail!(GateFailed, "message", hint: "use --force")
///   domain_bail!("message")  // defaults to Validation kind
macro_rules! domain_bail {
    ($kind:ident, $fmt:literal $(, $arg:expr)* , hint: $hint:expr) => {
        return Err($crate::DomainError::with_hint(
            $crate::ErrorKind::$kind,
            format!($fmt $(, $arg)*),
            $hint.to_string(),
        ).into())
    };
    ($kind:ident, $fmt:literal $(, $arg:expr)*) => {
        return Err($crate::DomainError::new(
            $crate::ErrorKind::$kind,
            format!($fmt $(, $arg)*),
        ).into())
    };
    ($($arg:tt)*) => {
        return Err($crate::DomainError::new(
            $crate::ErrorKind::Validation,
            format!($($arg)*),
        ).into())
    };
}
pub(crate) use domain_bail;

/// Global quiet flag — set once at startup, read by command functions.
pub(crate) fn is_quiet() -> bool {
    crate::QUIET.load(std::sync::atomic::Ordering::Relaxed)
}

/// Global JSON output flag — set once at startup.
pub(crate) fn is_json_output() -> bool {
    crate::JSON_OUTPUT.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn is_quiet_json() -> bool {
    is_quiet() && is_json_output()
}

pub(crate) fn is_dry_run() -> bool {
    crate::DRY_RUN.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn print_publication_preview(push: bool) {
    if push {
        println!("  Would commit and attempt to push");
    } else {
        println!("  Would commit locally only");
    }
}

/// Notes and claims say who made them, so someone can ask. Projects may insist.
pub(crate) fn check_identity(
    config: &crate::config::ProjectConfig,
    agent: Option<&crate::core::AgentId>,
) -> Result<()> {
    if agent.is_some() {
        return Ok(());
    }
    if config.identity_required {
        return Err(crate::DomainError::with_hint(
            crate::ErrorKind::Validation,
            "this project needs a name on every note and claim (identity.required)".to_string(),
            "add --agent NAME, or set TKT_AGENT=NAME for the session".to_string(),
        )
        .into());
    }
    if !crate::nudge::advice_disabled() {
        eprintln!("  hint: recorded as anonymous; add --agent NAME or set TKT_AGENT to sign it");
    }
    Ok(())
}

/// Resolve the .tickets/ directory from cwd.
pub(crate) fn tickets_dir() -> Result<PathBuf> {
    let cwd = std::env::current_dir()?;
    let root = git::repo_root(&cwd)?;
    let dir = root.join(".tickets");
    if !dir.is_dir() {
        domain_bail!("no .tickets/ directory in {}", root.display());
    }
    Ok(dir)
}

/// Load project-level config from .tickets/config.toml.
/// Warns on unknown keys. Returns defaults if file is missing.
pub(crate) fn project_config(tickets_dir: &Path) -> Result<crate::config::ProjectConfig> {
    let cfg = crate::config::ProjectConfig::load(tickets_dir);
    cfg.validate()?;
    for key in &cfg.unknown_keys {
        eprintln!(
            "warning: unknown config key {:?} in .tickets/config.toml",
            key
        );
    }
    Ok(cfg)
}

/// Format a success message consistently.
pub(crate) fn success_msg(verb: &str, id: &str, slug: &str, detail: &str) -> String {
    format!(
        "{} {} {} {} ({})",
        crate::color::sym_ok(),
        verb,
        id,
        slug,
        detail
    )
}

/// Print a success message — emits JSON envelope when -o json, human text otherwise.
pub(crate) fn print_success(verb: &str, id: &str, slug: &str, detail: &str) {
    if is_json_output() {
        let result = format!("{} {} {} ({})", verb, id, slug, detail);
        crate::cli::emit_json_success(&result);
    } else {
        println!("{}", success_msg(verb, id, slug, detail));
    }
}

/// Preserve one machine-readable success result when quiet mode suppresses human output.
pub(crate) fn print_quiet_json_success(result: &str) {
    if is_quiet_json() {
        crate::cli::emit_json_success(result);
    }
}

/// Extract slug from a ticket filename like "01-my-slug.md" → "my-slug"
pub(crate) fn slug_from_filename(path: &Path) -> String {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    // Strip leading digits and dash, strip .md
    if let Some(pos) = name.find('-') {
        name[pos + 1..].trim_end_matches(".md").to_string()
    } else {
        name.trim_end_matches(".md").to_string()
    }
}
