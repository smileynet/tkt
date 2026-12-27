//! Plan heterogeneous batches against a single corpus, using normal publication paths.
use super::common::{is_dry_run, tickets_dir};
use crate::{
    core::{
        self,
        managed::{self, Criterion},
        validate, TicketFile,
    },
    effects::{FileEffect, FilePlan, Mode},
    git,
    mutation::MutationContext,
    reservation,
    transaction::{GitTransaction, PublishResult},
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Plan {
    Create { create: Vec<Create> },
    Edit { head: String, edit: Vec<Edit> },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    #[serde(rename = "ref")]
    key: String,
    slug: String,
    title: String,
    body: String,
    criteria: Vec<Criterion>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    depends_on: Vec<String>,
    #[serde(default)]
    features: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    id: String,
    title: Option<String>,
    criteria: Option<Vec<Criterion>>,
    tags: Option<Vec<String>>,
    depends_on: Option<Vec<String>>,
}

pub fn run(path: &str, review: Option<&str>) -> Result<i32> {
    let raw = if path == "-" {
        std::io::read_to_string(std::io::stdin())?
    } else {
        std::fs::read_to_string(path)?
    };
    let data = match serde_json::from_str(&raw)
        .context("Expected {create:[...]} or {head:...,edit:[...]}")?
    {
        Plan::Create { create } => {
            ensure!(review.is_none(), "--review applies only to edits");
            create_graph(&create)?
        }
        Plan::Edit { head, edit } => edit_graph(&head, edit, review)?,
    };
    println!(
        "{}",
        reservation::with_receipt(json!({"ok":true,"dry_run":is_dry_run(),"result":data}))
    );
    Ok(0)
}

fn title_ok(title: &str) -> Result<()> {
    ensure!(!title.trim().is_empty(), "Empty title");
    validate::validate_free_text(title, "title", 200).map_err(anyhow::Error::msg)
}
fn tags_ok(tags: &[String]) -> Result<()> {
    for tag in tags {
        ensure!(
            !tag.trim().is_empty() && !tag.contains(','),
            "Empty or comma-separated tag"
        );
        validate::validate_free_text(tag, "tag", 200).map_err(anyhow::Error::msg)?;
    }
    Ok(())
}
fn graph(corpus: &[core::Ticket], changes: &[TicketFile]) -> Result<()> {
    let changed: Vec<_> = changes
        .iter()
        .map(|f| core::Ticket::parse_str(&f.serialize(), &f.path))
        .collect::<Result<_>>()?;
    let targets: BTreeSet<_> = changed.iter().map(|t| t.id.as_str()).collect();
    ensure!(
        !targets.is_empty() && targets.len() == changed.len(),
        "Empty batch or repeated ticket"
    );
    let mut all: Vec<_> = corpus
        .iter()
        .filter(|t| !targets.contains(t.id.as_str()))
        .cloned()
        .collect();
    for t in &changed {
        managed::check(&t.file)?;
        let mut seen = BTreeSet::new();
        for id in &t.blocked_by {
            ensure!(
                seen.insert(id)
                    && (targets.contains(id.as_str()) || all.iter().any(|other| other.id == *id)),
                "Duplicate or missing dependency {id}"
            );
        }
    }
    all.extend(changed);
    ensure!(
        crate::findings::check_cycles(&all).is_empty(),
        "Dependency cycle"
    );
    Ok(())
}

fn create_graph(rows: &[Create]) -> Result<Value> {
    let dir = tickets_dir()?;
    let txn = GitTransaction::new(&dir)?;
    let corpus = core::load_corpus(&dir)?;
    let slugs: Vec<_> = rows.iter().map(|r| r.slug.clone()).collect();
    let request = json!({"create":rows});
    let digest = format!("{:x}", Sha256::digest(serde_json::to_vec(&request)?));
    let mut unique = BTreeSet::new();
    let mut refs = BTreeSet::new();
    let mut prior = BTreeMap::new();
    ensure!(!rows.is_empty(), "Empty batch");
    for r in rows {
        validate::validate_slug(&r.slug).map_err(anyhow::Error::msg)?;
        validate::validate_slug(&r.key).map_err(anyhow::Error::msg)?;
        ensure!(
            unique.insert(r.slug.to_lowercase()) && refs.insert(&r.key),
            "Repeated slug or reference"
        );
        title_ok(&r.title)?;
        tags_ok(&r.tags)?;
        ensure!(
            !r.body.contains('\0') && core::ac_section_range(&r.body).is_none(),
            "Supply the checklist only through criteria"
        );
        ensure!(
            r.features.iter().collect::<BTreeSet<_>>().len() == r.features.len(),
            "Duplicate feature"
        );
        for rule in &r.features {
            let (id, n) = rule.rsplit_once('@').context("Expected feature@revision")?;
            ensure!(
                !id.trim().is_empty() && n.parse::<u32>()? > 0,
                "Invalid feature revision"
            );
        }
        let marker = format!("{digest}-{}", r.key);
        for t in corpus
            .iter()
            .filter(|t| t.file.get("batch_key") == Some(&marker))
        {
            ensure!(
                prior.insert(&r.key, t.id.clone()).is_none(),
                "Duplicate receipt"
            );
        }
    }
    let report = |ids: &BTreeMap<&String, String>, files: &[TicketFile], retry: bool| {
        let mut links: BTreeMap<&String, Vec<&String>> = BTreeMap::new();
        for row in rows {
            for feature in &row.features {
                links.entry(feature).or_default().push(&ids[&row.key]);
            }
        }
        let pending: Vec<_> = links
            .into_iter()
            .map(|(rule, tickets)| json!({"rule":rule,"tickets":tickets}))
            .collect();
        json!({"ids":ids,"pending_links":pending,"replayed":retry,"tickets":files.iter().map(TicketFile::serialize).collect::<Vec<_>>()})
    };
    if !prior.is_empty() {
        ensure!(
            prior.len() == rows.len(),
            "Partial receipt. Reconcile before retrying"
        );
        return Ok(report(&prior, &[], true));
    }
    let context = crate::context::load(&dir);
    let allocate = || -> Result<Value> {
        let names = txn.scan_names()?;
        for name in &names {
            if let Some((_, slug)) = name.trim_end_matches(".md").split_once('-') {
                ensure!(
                    !unique.contains(&slug.to_lowercase()),
                    "Slug exists: {slug}"
                );
            }
        }
        let width = core::id_width(&names);
        let render = |base: u64| -> Result<_> {
            let ids: BTreeMap<_, _> = rows
                .iter()
                .enumerate()
                .map(|(i, r)| (&r.key, format!("{:0>width$}", base + i as u64)))
                .collect();
            let mut files = Vec::new();
            for r in rows {
                let id = &ids[&r.key];
                let mut deps = Vec::new();
                for dep in &r.depends_on {
                    if let Some(key) = dep.strip_prefix('@') {
                        deps.push(
                            ids.get(&key.to_owned())
                                .context("Unknown batch reference")?
                                .clone(),
                        );
                    } else {
                        validate::validate_id(dep).map_err(anyhow::Error::msg)?;
                        ensure!(
                            corpus.iter().any(|t| t.id == *dep),
                            "Unknown existing dependency {dep}"
                        );
                        deps.push(dep.clone());
                    }
                }
                let mut tags = r.tags.clone();
                for tag in &context.include {
                    if !tags.contains(tag) {
                        tags.push(tag.clone());
                    }
                }
                let content = core::new_ticket_text(&core::NewTicketParams {
                    id,
                    title: &r.title,
                    body: Some(&format!("\n{}\n", r.body)),
                    blocked_by: &deps,
                    tags: &tags,
                    env: None,
                    spec: None,
                    priority: None,
                    status: None,
                    validation_criteria: &[],
                    requires: &[],
                    agent_eligibility: &core::AgentEligibility::Any,
                });
                let mut f =
                    TicketFile::parse_str(&content, &dir.join(format!("{id}-{}.md", r.slug)))?;
                f.set_field("batch_key", &format!("{digest}-{}", r.key));
                managed::apply(&mut f, &r.criteria)?;
                files.push(f);
            }
            graph(&corpus, &files)?;
            Ok((files, ids))
        };
        let guess = core::max_id(&names).checked_add(1).context("ID overflow")?;
        guess
            .checked_add(rows.len() as u64)
            .context("ID overflow")?;
        let mut rendered = render(guess)?;
        let base = reservation::allocate(&txn, &names, &slugs, &request)?;
        if base != guess {
            rendered = render(base)?;
        }
        let (files, ids) = rendered;
        let paths: Vec<_> = files
            .iter()
            .map(|f| format!(".tickets/{}", f.path.file_name().unwrap().to_string_lossy()))
            .collect();
        FilePlan(
            files
                .iter()
                .map(|f| FileEffect::CreateNoClobber {
                    path: f.path.clone(),
                    text: f.serialize(),
                    executable: false,
                })
                .collect(),
        )
        .execute(Mode::current())?;
        txn.commit_created(
            &paths.iter().map(String::as_str).collect::<Vec<_>>(),
            &format!("chore(tickets): create {}", slugs.join(", ")),
            None,
        )?;
        Ok(report(&ids, &files, false))
    };
    let mut data = allocate()?;
    if is_dry_run() {
        crate::effects::Phase::AllocationPublication(crate::transaction::AllocationPlan::Attempt(
            &txn,
        ))
        .execute(Mode::current())?;
    } else {
        if matches!(txn.try_push()?, PublishResult::NeedsRetry) {
            data = allocate()?;
            txn.push_retry()?;
        }
        reservation::complete(&txn)?;
    }
    Ok(data)
}

fn edit_graph(head: &str, rows: Vec<Edit>, review: Option<&str>) -> Result<Value> {
    let ctx = MutationContext::open()?;
    let check_head = || -> Result<()> {
        ensure!(
            git::git(&ctx.repo, &["rev-parse", "HEAD"])? == head,
            "Stale HEAD. Preview again"
        );
        Ok(())
    };
    check_head()?;
    let mut paths = Vec::new();
    let mut files = Vec::new();
    let mut diff = Vec::new();
    for row in rows {
        let t = ctx.find_ticket(&row.id)?;
        ensure!(
            row.id == t.id && !t.status.is_terminal(),
            "Expected a full, active ticket ID"
        );
        ctx.require_current(t)?;
        let mut f = t.file.clone();
        let path = ctx.rel_path(&f.path);
        ensure!(
            git::git(&ctx.repo, &["status", "--porcelain", "--", &path])?.is_empty(),
            "Dirty target {path}"
        );
        if let Some(title) = row.title {
            title_ok(&title)?;
            f.set_field(
                "title",
                &format!("\"{}\"", core::yaml_scalar_escape(&title)),
            );
        }
        if let Some(tags) = row.tags {
            tags_ok(&tags)?;
            if tags.is_empty() {
                f.remove_field("tags")
            } else {
                f.set_field("tags", &serde_json::to_string(&tags)?);
            }
        }
        if let Some(deps) = row.depends_on {
            for id in &deps {
                validate::validate_id(id).map_err(anyhow::Error::msg)?;
            }
            f.set_blocked_by(&deps);
        }
        if let Some(rows) = row.criteria {
            managed::apply(&mut f, &rows)?;
        }
        let before = t.file.serialize();
        let after = f.serialize();
        ensure!(before != after, "No change to {}", t.id);
        diff.push(json!({"path":path,"before":before,"after":after}));
        paths.push(path);
        files.push(f);
    }
    graph(&ctx.corpus, &files)?;
    let digest = format!("{:x}", Sha256::digest(serde_json::to_vec(&(head, &diff))?));
    ensure!(
        is_dry_run() || review == Some(&digest),
        "Preview with --dry-run and pass the matching --review digest"
    );
    check_head()?;
    crate::effects::replace_together(files.iter().map(TicketFile::write_effect).collect())?;
    ctx.publish(
        &paths.iter().map(String::as_str).collect::<Vec<_>>(),
        "chore(tickets): apply reviewed batch edits",
        None,
        None,
    )?;
    Ok(json!({"review":digest,"changes":diff}))
}
