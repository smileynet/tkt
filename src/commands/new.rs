//! `tkt new` — allocate a new ticket id (fetch, scan, create, commit, push).

use anyhow::Result;

use crate::commands::common::{
    domain_bail, is_dry_run, is_json_output, is_quiet, is_quiet_json, project_config, tickets_dir,
};
use crate::core::{self, validate};
use crate::transaction::{GitTransaction, PublishResult};

#[allow(clippy::too_many_arguments)]
pub fn run(
    slug: &str,
    title: Option<&str>,
    body: Option<&str>,
    template: Option<&str>,
    spec: Option<&str>,
    parent: Option<&str>,
    env: Option<&str>,
    priority: Option<&str>,
    status: Option<&str>,
    blocked_by: &[String],
    validation_criteria: &[String],
    explicit_tags: &[String],
    requires: &[String],
    agents: &[String],
    exclude_agents: &[String],
) -> Result<i32> {
    if let Err(e) = validate::validate_slug(slug) {
        domain_bail!("{}", e);
    }

    let title_owned = slug.replace('-', " ");
    let title = title.unwrap_or(&title_owned);
    if let Err(e) = validate::validate_free_text(title, "title", 200) {
        domain_bail!("{}", e);
    }
    if let Some(s) = spec {
        if let Err(e) = validate::validate_free_text(s, "spec", 100) {
            domain_bail!("{}", e);
        }
    }
    if let Some(parent) = parent {
        if let Err(e) = validate::validate_id(parent) {
            domain_bail!("--parent: {}", e);
        }
    }
    if let Some(e) = env {
        if let Err(err) = validate::validate_env(e) {
            domain_bail!("{}", err);
        }
    }
    if env.is_some_and(|e| e != "either") && !requires.is_empty() {
        domain_bail!("--env and --requires are mutually exclusive; omit --env or use --env either");
    }
    if let Some(p) = priority {
        if let Err(err) = validate::validate_priority(p) {
            domain_bail!("{}", err);
        }
    }
    if let Some(s) = status {
        if s == "done" || s == "cancelled" {
            let (message, hint) = if s == "done" {
                (
                    "status done can only be set by close",
                    "create the ticket as open or backlog, then use tkt close <id> so closure gates run",
                )
            } else {
                (
                    "status cancelled can only be set by cancel",
                    "create the ticket as open or backlog, then use tkt cancel <id>",
                )
            };
            return Err(crate::DomainError::with_hint(
                crate::ErrorKind::Validation,
                message.to_string(),
                hint.to_string(),
            )
            .into());
        }
        if let Err(err) = validate::validate_status(s) {
            domain_bail!("{}", err);
        }
    }
    for dep in blocked_by {
        if let Err(e) = validate::validate_id(dep) {
            domain_bail!("--blocked-by: {}", e);
        }
    }
    let dir = tickets_dir()?;
    let corpus = core::load_corpus(&dir)?;
    if let Some(parent) = parent {
        if !corpus.iter().any(|ticket| ticket.id == parent) {
            domain_bail!(NotFound, "parent ticket {} not found", parent);
        }
    }
    let agent_eligibility = if !agents.is_empty() {
        core::AgentEligibility::allow(agents).map_err(|error| {
            crate::DomainError::new(crate::ErrorKind::Validation, error.to_string())
        })?
    } else if !exclude_agents.is_empty() {
        core::AgentEligibility::exclude(exclude_agents).map_err(|error| {
            crate::DomainError::new(crate::ErrorKind::Validation, error.to_string())
        })?
    } else {
        core::AgentEligibility::Any
    };
    let pcfg = project_config(&dir)?;
    let body = super::creation_body::load(&dir, body, template)?;

    // Enforce validation_criteria at creation if configured
    if pcfg.close_require_validation_criteria && validation_criteria.is_empty() {
        return Err(crate::DomainError::with_hint(
            crate::ErrorKind::GateFailed,
            "project requires validation_criteria (define what \"done\" means)".to_string(),
            "add --validation \"criteria\" for each success condition".to_string(),
        )
        .into());
    }

    // Merge explicit tags with context auto-tags (context include tags are inherited)
    let effective_tags: Vec<String> = {
        let ctx = crate::context::load(&dir);
        let mut tags: Vec<String> = explicit_tags.to_vec();
        for t in &ctx.include {
            if !tags.contains(t) {
                tags.push(t.clone());
            }
        }
        tags
    };

    let priority = if priority.is_none() {
        pcfg.new_default_priority
            .map(|value| value.as_str())
            .or(priority)
    } else {
        priority
    };

    let txn = GitTransaction::new(&dir)?;

    let names = txn.scan_names()?;
    let request = serde_json::json!([
        "new",
        slug,
        title,
        body,
        spec,
        parent,
        env,
        priority,
        status,
        blocked_by,
        validation_criteria,
        effective_tags,
        requires,
        agents,
        exclude_agents
    ]);
    let allocate = |names: &[String]| -> Result<String> {
        let n = crate::reservation::allocate(&txn, names, &[slug.to_owned()], &request)?;
        Ok(format!("{n:0width$}", width = core::id_width(names)))
    };
    let tid = allocate(&names)?;
    if let Some(parent) = parent {
        if let Err(e) = validate::validate_parent_ref(&tid, parent) {
            domain_bail!("{}", e);
        }
    }

    let dep_strs: Vec<&str> = blocked_by.iter().map(|s| s.as_str()).collect();
    if let Err(e) = validate::validate_no_self_dep(&tid, &dep_strs) {
        domain_bail!("{}", e);
    }

    let filename = format!("{}-{}.md", tid, slug);
    let path = dir.join(&filename);

    let content = core::new_ticket_text(&core::NewTicketParams {
        id: &tid,
        title,
        body: body.as_deref(),
        blocked_by,
        env,
        spec,
        priority,
        status,
        validation_criteria,
        tags: &effective_tags,
        requires,
        agent_eligibility: &agent_eligibility,
    });
    let content = add_parent(content, parent, &path)?;
    crate::effects::FilePlan(vec![crate::effects::FileEffect::CreateNoClobber {
        path: path.clone(),
        text: content,
        executable: false,
    }])
    .execute(crate::effects::Mode::current())?;

    let rel_path = format!(".tickets/{}", filename);
    // Dry-run: show what would happen without writing
    if is_dry_run() {
        let _ = txn.commit_created(
            &[&rel_path],
            &format!("chore(tickets): new {} {}", tid, slug),
            Some((&pcfg, crate::lifecycle::Event::New)),
        )?;
        let _ = crate::nudge::record_and_check(&txn.repo, &effective_tags, blocked_by);
        crate::effects::Phase::AllocationPublication(crate::transaction::AllocationPlan::Attempt(
            &txn,
        ))
        .execute(crate::effects::Mode::current())?;

        if is_quiet_json() {
            crate::cli::emit_json_created_with_hints(
                &format!("would create {}", filename),
                &tid,
                &rel_path,
                &[],
            );
        } else {
            println!("Would create .tickets/{}", filename);
            println!(
                "  id: {}, status: {}, priority: {}",
                tid,
                status.unwrap_or("open"),
                priority.unwrap_or("medium")
            );
            if !blocked_by.is_empty() {
                println!("  blocked_by: {:?}", blocked_by);
            }
            if let Some(parent) = parent {
                println!("  parent: {}", parent);
            }
            if !validation_criteria.is_empty() {
                println!("  validation_criteria: {} items", validation_criteria.len());
            }
            super::common::print_publication_preview(txn.remote);
        }
        return Ok(0);
    }

    let hook = txn.commit_created(
        &[&rel_path],
        &format!("chore(tickets): new {} {}", tid, slug),
        Some((&pcfg, crate::lifecycle::Event::New)),
    )?;

    // Advisory batch nudge: record this `new` and, on a burst of shared-scope
    // creates, surface a suggestion to use `tkt batch`. Advisory only.
    let hint = crate::nudge::record_and_check(&txn.repo, &effective_tags, blocked_by);

    let hook_commit = hook.and_then(|hook| hook.capture(&txn.repo));
    let publication = txn.try_push();
    if let Some(commit) = hook_commit {
        if !matches!(&publication, Ok(PublishResult::NeedsRetry)) {
            crate::lifecycle::dispatch(
                &pcfg,
                &txn.repo,
                crate::lifecycle::Event::New,
                &tid,
                &commit,
            );
        }
    }
    match publication? {
        PublishResult::Done(outcome) => {
            crate::reservation::complete(&txn)?;
            if is_quiet() && !is_json_output() {
                println!("{}", tid);
            } else {
                let detail = match outcome {
                    crate::transaction::PublishOutcome::LocalOnly => "local only",
                    _ => "pushed",
                };
                emit_created(
                    &tid,
                    slug,
                    &rel_path,
                    detail,
                    hint.as_ref(),
                    crate::features::advice(&txn.repo, "new", &tid, title),
                );
            }
            Ok(0)
        }
        PublishResult::NeedsRetry => {
            let names = txn.scan_names()?;
            let tid2 = allocate(&names)?;
            let filename2 = format!("{}-{}.md", tid2, slug);
            let path2 = dir.join(&filename2);
            let content2 = core::new_ticket_text(&core::NewTicketParams {
                id: &tid2,
                title,
                body: body.as_deref(),
                blocked_by,
                env,
                spec,
                priority,
                status,
                validation_criteria,
                tags: &effective_tags,
                requires,
                agent_eligibility: &agent_eligibility,
            });
            let content2 = add_parent(content2, parent, &path2)?;
            crate::effects::FilePlan(vec![crate::effects::FileEffect::CreateNoClobber {
                path: path2.clone(),
                text: content2,
                executable: false,
            }])
            .execute(crate::effects::Mode::current())?;
            let rel_path2 = format!(".tickets/{}", filename2);
            let hook = txn.commit_created(
                &[&rel_path2],
                &format!("chore(tickets): new {} {}", tid2, slug),
                Some((&pcfg, crate::lifecycle::Event::New)),
            )?;

            let hook_commit = hook.and_then(|hook| hook.capture(&txn.repo));
            let publication = txn.push_retry();
            if let Some(commit) = hook_commit {
                crate::lifecycle::dispatch(
                    &pcfg,
                    &txn.repo,
                    crate::lifecycle::Event::New,
                    &tid2,
                    &commit,
                );
            }
            publication?;
            crate::reservation::complete(&txn)?;
            if is_quiet() && !is_json_output() {
                println!("{}", tid2);
            } else {
                emit_created(
                    &tid2,
                    slug,
                    &rel_path2,
                    &format!("pushed, renumbered {}→{}", tid, tid2),
                    hint.as_ref(),
                    crate::features::advice(&txn.repo, "new", &tid2, title),
                );
            }
            Ok(0)
        }
    }
}

fn add_parent(content: String, parent: Option<&str>, path: &std::path::Path) -> Result<String> {
    let Some(parent) = parent else {
        return Ok(content);
    };
    let mut file = core::TicketFile::parse_str(&content, path)?;
    file.set_parent(parent);
    Ok(file.serialize())
}

/// Emit the `created` success line, routing an optional advisory nudge: human
/// mode prints prose to stderr; JSON mode carries it in the `hints[]` array.
/// Advisory only — never touches stdout in human mode, never changes exit code.
fn emit_created(
    id: &str,
    slug: &str,
    path: &str,
    detail: &str,
    hint: Option<&crate::nudge::Hint>,
    features: Option<serde_json::Value>,
) {
    use crate::commands::common::{is_json_output, success_msg};
    if is_json_output() {
        let result = format!("created {} {} ({})", id, slug, detail);
        let hints = hint.map(std::slice::from_ref).unwrap_or(&[]);
        crate::cli::emit_creation(&result, id, path, hints, features);
    } else {
        println!("{}", success_msg("created", id, slug, detail));
        if let Some(h) = hint {
            eprintln!(
                "  {} {}\n    → {}\n    ({})",
                crate::color::sym_arrow(),
                h.message,
                h.suggested_command,
                h.disable
            );
        }
    }
}
