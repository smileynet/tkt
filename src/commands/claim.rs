//! `tkt claim` — mark an open ticket as in_progress.

use anyhow::Result;

use crate::commands::common::{
    check_identity, domain_bail, is_dry_run, is_json_output, is_quiet, is_quiet_json,
    print_quiet_json_success, print_success, slug_from_filename,
};
use crate::core::{AgentEligibilityMismatch, AgentId, Status};
use crate::mutation::MutationContext;

pub fn run(id: &str, agent: Option<&AgentId>, force: bool) -> Result<i32> {
    let ctx = MutationContext::open()?;
    let t = ctx.find_ticket(id)?;
    let id = t.id.as_str();

    if let Some(remote_status) = ctx.remote_status(t) {
        if remote_status != "open" {
            domain_bail!(
                Conflict,
                "{} is {}, not open (updated on remote)",
                id,
                remote_status
            );
        }
    }
    if t.status != Status::Open {
        domain_bail!(AlreadyDone, "{} is {}, not open", t.id, t.status.as_str());
    }
    if let Some(owner) = t.assignee.as_ref() {
        if Some(owner) != agent && !force {
            domain_bail!(
                Conflict,
                "cannot claim {}: assigned to {} (use --force for an explicit scheduling override)",
                id,
                owner.as_str()
            );
        }
    }
    if !force {
        if let Err(reason) = t.agent_eligibility.check(agent) {
            let detail = match reason {
                AgentEligibilityMismatch::IdentityRequired => "this ticket is agent-restricted; identify this invocation with --agent <id> or TKT_AGENT",
                AgentEligibilityMismatch::NotInAllowList => "the current agent is not in this ticket's allow list",
                AgentEligibilityMismatch::ExplicitlyExcluded => "the current agent is explicitly excluded from this ticket",
            };
            domain_bail!(
                GateFailed,
                "cannot claim {}: {} (use --force for an explicit scheduling override)",
                id,
                detail
            );
        }
    }

    check_identity(&ctx.config, agent)?;

    let mut file = t.file.clone();
    file.set_status(Status::InProgress);
    if agent.is_some() {
        file.set_assignee(agent);
    }
    let plan = super::sync_plan::update_status(&ctx.repo, &t.id, Status::InProgress)?;
    let plan_changed = plan.is_some();
    crate::effects::replace_together(plan.into_iter().chain([file.write_effect()]).collect())?;

    let rel_path = ctx.rel_path(&file.path);
    let mut paths = vec![rel_path.as_str()];
    if plan_changed {
        paths.push("docs/plan.md");
    }
    ctx.publish(
        &paths,
        &format!("chore(tickets): claim {}", id),
        None,
        Some((crate::lifecycle::Event::Claim, id)),
    )?;

    if is_dry_run() {
        if is_quiet_json() {
            print_quiet_json_success(&format!("would claim {}", t.id));
        } else {
            println!(
                "Would claim {} {} (open → in_progress)",
                t.id,
                slug_from_filename(&t.path)
            );
            super::common::print_publication_preview(ctx.upstream.is_some());
        }
        return Ok(0);
    }

    if let Some(features) = crate::features::advice(&ctx.repo, "claim", &t.id, &t.title) {
        if is_json_output() {
            let result = format!(
                "claimed {} {} ({} in_progress)",
                t.id,
                slug_from_filename(&file.path),
                crate::color::sym_arrow()
            );
            println!(
                "{}",
                crate::mutation::with_branch(
                    serde_json::json!({"ok":true,"result":result,"features":features})
                )
            );
            return Ok(0);
        }
    }
    if !is_quiet() || is_json_output() {
        print_success(
            "claimed",
            &t.id,
            &slug_from_filename(&file.path),
            &format!("{} in_progress", crate::color::sym_arrow()),
        );
    }
    Ok(0)
}
