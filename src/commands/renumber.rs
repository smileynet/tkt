//! `tkt renumber` — move a ticket to a new ID atomically.

use anyhow::Result;

use crate::commands::common::{
    domain_bail, is_dry_run, is_json_output, is_quiet, is_quiet_json, print_quiet_json_success,
    print_success,
};
use crate::core::validate;
use crate::mutation::MutationContext;
use crate::renumber::{apply_renumber, materialize_renumber, RenumberPlan};

pub fn run(old_id: &str, new_id: &str, file_hint: Option<&str>) -> Result<i32> {
    if let Err(e) = validate::validate_id(new_id) {
        domain_bail!("new id: {}", e);
    }

    let ctx = MutationContext::open()?;

    // A shared id is resolved below with --file; only a short one needs looking up.
    let old_id = if ctx.corpus.iter().any(|ticket| ticket.id == old_id) {
        old_id
    } else {
        ctx.find_ticket(old_id)?.id.as_str()
    };

    // Plan
    let plan = RenumberPlan::single(&ctx.corpus, old_id, new_id, file_hint)
        .map_err(|e| crate::DomainError::new(crate::ErrorKind::Validation, e.to_string()))?;
    let materialized = materialize_renumber(&ctx.tickets_dir, &plan, true)
        .map_err(|e| crate::DomainError::new(crate::ErrorKind::Validation, e.to_string()))?;

    // Apply
    let result = apply_renumber(&materialized)?;

    // Publish
    let path_refs: Vec<&str> = result.staged_paths.iter().map(|s| s.as_str()).collect();
    ctx.publish(
        &path_refs,
        &format!("chore(tickets): renumber {} -> {}", old_id, new_id),
        None,
        None,
    )?;

    if is_dry_run() {
        if is_quiet_json() {
            print_quiet_json_success(&format!("would renumber {} to {}", old_id, new_id));
        } else {
            println!("Would renumber {} → {}", old_id, new_id);
        }
        return Ok(0);
    }

    // Report
    if !is_quiet() || is_json_output() {
        let detail = if result.refs_updated > 0 {
            format!("{} refs updated", result.refs_updated)
        } else {
            String::new()
        };
        print_success("renumbered", old_id, &format!("→ {}", new_id), &detail);
    }
    Ok(0)
}
