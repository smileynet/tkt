use clap::{Parser, Subcommand};

const fn version_string() -> &'static str {
    const HASH: &str = env!("TKT_GIT_HASH");
    if HASH.is_empty() {
        env!("CARGO_PKG_VERSION")
    } else {
        concat!(env!("CARGO_PKG_VERSION"), " (", env!("TKT_GIT_HASH"), ")")
    }
}

#[derive(Parser)]
#[command(
    name = "tkt",
    about = "Git-native ticket CLI (.tickets/ contract)",
    version = version_string(),
    after_help = "For machine-readable command schemas: tkt capabilities -o json",
)]
pub(crate) struct Cli {
    /// Suppress human confirmations; -o json still emits structured success output
    #[arg(short, long, global = true)]
    quiet: bool,

    /// Color output: always, never, or auto (default: auto)
    #[arg(long, global = true)]
    color: Option<String>,

    /// Show what would happen without making changes
    /// Remote-backed previews use cached refs; final allocation/publication remains unresolved
    #[arg(long, global = true)]
    dry_run: bool,

    /// Commit ticket changes locally without pushing; new/batch still fetch read-only to skip remote ids
    #[arg(long, global = true)]
    no_push: bool,

    /// Output format: json or text (default: text); JSON is preserved with --quiet
    #[arg(short = 'o', long = "output", global = true)]
    output_format: Option<String>,

    /// Current agent identity (overrides TKT_AGENT)
    #[arg(long, global = true)]
    agent: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(clap::Args)]
struct DoneArgs {
    /// Last 604,800 seconds in UTC, inclusive; unknown dates remain visible
    #[arg(long)]
    week: bool,
    /// Bypass tag context; completion dates still use bounded Git history
    #[arg(long)]
    all_context: bool,
}

#[derive(clap::Args)]
struct ImportArgs {
    /// Read open GitHub issues only; at most 999 received objects and less than 10 MiB JSON
    #[arg(long, required = true)]
    github: bool,
    /// Explicit github.com OWNER/NAME; otherwise use this checkout's origin
    #[arg(long)]
    repo: Option<String>,
    /// Require this source label; source labels are preserved without local mapping
    #[arg(long)]
    label: Option<String>,
    /// Shared local validation criterion for every new issue (repeatable, at most 16)
    #[arg(long = "validation", visible_alias = "vc", num_args = 1, action = clap::ArgAction::Append)]
    validation_criteria: Vec<String>,
}

#[derive(clap::Args)]
struct BatchArgs {
    /// Structured create or edit JSON file (- for stdin)
    #[arg(long,conflicts_with_all=["items","template","spec","parent","env","priority","status","blocked_by","validation_criteria","tags","requires","agents","exclude_agents"])]
    input: Option<String>,
    /// Apply an edit using the digest from its dry run
    #[arg(long, requires = "input")]
    review: Option<String>,
    #[arg(required_unless_present = "input")]
    items: Vec<String>,
    /// Body template from .tickets/templates/<name>.md
    #[arg(long)]
    template: Option<String>,
    #[arg(long)]
    spec: Option<String>,
    /// Parent ticket id
    #[arg(long)]
    parent: Option<String>,
    #[arg(long)]
    env: Option<String>,
    #[arg(long)]
    priority: Option<String>,
    #[arg(long)]
    status: Option<String>,
    #[arg(long, value_delimiter = ',')]
    blocked_by: Option<Vec<String>>,
    /// Validation criteria (repeatable)
    #[arg(long = "validation", visible_alias = "vc", num_args = 1, action = clap::ArgAction::Append)]
    validation_criteria: Vec<String>,
    /// Tags for categorization (repeatable, also auto-applied from active context)
    #[arg(long = "tags", value_delimiter = ',')]
    tags: Vec<String>,
    /// Machine capabilities required (e.g., gpu,linux,corp)
    #[arg(long = "requires", value_delimiter = ',')]
    requires: Vec<String>,
    #[arg(long, value_delimiter = ',', conflicts_with = "exclude_agents")]
    agents: Vec<String>,
    #[arg(long, value_delimiter = ',')]
    exclude_agents: Vec<String>,
}

#[derive(clap::Args)]
struct NewArgs {
    slug: String,
    #[arg(long)]
    title: Option<String>,
    /// Ticket body text, @file, or - for stdin
    #[arg(long, conflicts_with = "template")]
    body: Option<String>,
    /// Body template from .tickets/templates/<name>.md
    #[arg(long)]
    template: Option<String>,
    #[arg(long)]
    spec: Option<String>,
    /// Parent ticket id
    #[arg(long)]
    parent: Option<String>,
    #[arg(long)]
    env: Option<String>,
    #[arg(long)]
    priority: Option<String>,
    #[arg(long)]
    status: Option<String>,
    #[arg(long, value_delimiter = ',')]
    blocked_by: Option<Vec<String>>,
    /// Validation criteria (repeatable)
    #[arg(long = "validation", visible_alias = "vc", num_args = 1, action = clap::ArgAction::Append)]
    validation_criteria: Vec<String>,
    /// Tags for categorization (repeatable, also auto-applied from active context)
    #[arg(long = "tags", value_delimiter = ',')]
    tags: Vec<String>,
    /// Machine capabilities required (e.g., gpu,linux,corp)
    #[arg(long = "requires", value_delimiter = ',')]
    requires: Vec<String>,
    /// Agents allowed to pick up the ticket
    #[arg(long, value_delimiter = ',', conflicts_with = "exclude_agents")]
    agents: Vec<String>,
    /// Agents excluded from picking up the ticket
    #[arg(long, value_delimiter = ',')]
    exclude_agents: Vec<String>,
}

#[derive(clap::Args)]
struct NoteArgs {
    /// Tickets that get the note, all in one commit
    #[arg(required = true)]
    ids: Vec<String>,
    #[arg(long, value_name = "TEXT|@FILE|-")]
    append: String,
}

#[derive(Subcommand)]
enum Commands {
    /// Save literal body text outside the numbered ticket store.
    Draft {
        slug: String,
        #[arg(long)]
        body: String,
    },
    /// Inspect pending ticket numbers or initialize the shared ledger.
    Allocation {
        #[arg(long, conflicts_with = "abandon")]
        init: Option<u64>,
        #[arg(long)]
        abandon: Option<String>,
    },
    /// Report current done tickets using verified Git transitions, with explicit unknown dates
    Done(DoneArgs),
    /// Create local open tickets from a bounded read-only GitHub snapshot
    Import(ImportArgs),
    /// Append explicit UTF-8 text as a dated ticket note without opening an editor
    Note(NoteArgs),
    /// Revert a receipted new/claim/close at clean HEAD; no history reset
    Undo,
    /// Explicit optional advisory pre-commit hook (shared repository worktrees)
    Hooks {
        #[arg(value_enum)]
        action: crate::commands::hooks::Action,
    },
    /// Frontier: open tickets with all deps done, env-filtered, priority-aware
    Ready {
        #[arg(long)]
        json: bool,
        /// Scope to direct children of an existing parent (intersects tag context)
        #[arg(long)]
        parent: Option<String>,
        /// Keep this priority and above; unset ticket priority counts as medium
        #[arg(long)]
        priority: Option<String>,
    },
    /// Initialize .tickets/ and deploy agent integration files
    Init {
        /// Write agent snippet into a file (default: AGENTS.md) using markers
        #[arg(long)]
        write: Option<Option<String>>,
        /// Generate for a specific agent tool
        #[arg(long, value_parser = ["agents", "claude", "cursor", "kiro", "copilot", "opencode", "windsurf"])]
        target: Option<String>,
        /// Generate for all known agent tools
        #[arg(long)]
        all: bool,
        /// Skip directory/config creation, only output agent snippet
        #[arg(long)]
        agent_only: bool,
        /// Explicitly generate owned advisory native write-hook configuration
        #[arg(long, value_enum, conflicts_with_all = ["write", "target", "all", "agent_only"])]
        write_nudge: Option<crate::commands::native_nudge::Target>,
        /// Install, check or remove the selected owned native hook entries
        #[arg(long, value_enum, requires = "write_nudge", default_value = "install")]
        nudge_action: crate::commands::native_nudge::Action,
    },
    /// Print the full manual for agents
    Manual,
    /// Health check: verify setup, find issues, scan multiple projects
    Doctor {
        /// Path to scan for .tickets/ dirs (omit for current project only)
        path: Option<String>,
        /// Apply safe fixes to fixable issues
        #[arg(long)]
        fix: bool,
        /// Treat warnings as errors
        #[arg(long)]
        strict: bool,
    },
    /// Normalize ticket frontmatter style (quoting, field order, whitespace)
    Lint {
        /// Report deviations without fixing (exit 1 if any file would change)
        #[arg(long)]
        check: bool,
        /// Specific ticket IDs to lint (omit for all)
        ids: Vec<String>,
    },
    /// Convert foreign ticket schemas to tkt format
    Migrate {
        /// Source format to convert from (available: tk)
        #[arg(long)]
        from: Option<String>,
        /// Detect and report the current ticket format
        #[arg(long)]
        detect: bool,
        /// Apply a reviewed migration plan (use after --dry-run)
        #[arg(long, conflicts_with = "detect")]
        confirm: bool,
    },
    /// Allocate a new ticket id (fetch, scan, create, commit, push)
    New(NewArgs),
    /// Allocate N sequential ids in one commit/push
    Batch(BatchArgs),
    /// Set, show, or clear the active tag context for scoped work
    Context {
        /// Tags to set (+tag to include, -tag to exclude, bare word = include)
        tags: Vec<String>,
        /// Clear the active context
        #[arg(long)]
        clear: bool,
    },
    /// Mark open ticket in_progress (pushed = visible WIP)
    Claim {
        id: String,
        /// Override agent eligibility (scheduling override, not authorization)
        #[arg(long)]
        force: bool,
    },
    /// Name the agent an open ticket is for, without starting it
    Assign {
        #[arg(required = true)]
        ids: Vec<String>,
        /// Agent the work is for
        #[arg(long, value_name = "AGENT", value_parser = crate::core::AgentId::parse)]
        to: crate::core::AgentId,
        /// Take over a ticket assigned to someone else, or ignore its eligibility
        #[arg(long)]
        force: bool,
    },
    /// Clear the assignee of an open ticket
    Unassign {
        #[arg(required = true)]
        ids: Vec<String>,
        /// Clear a ticket assigned to someone else
        #[arg(long)]
        force: bool,
    },
    /// List claims nobody has touched for a while; --apply returns them to open
    Unclaim {
        /// Only these tickets (default: every claim)
        ids: Vec<String>,
        /// Time since the last claim or note, in whole hours or days (24h, 7d)
        #[arg(long, value_name = "AGE")]
        older_than: String,
        /// Release the listed claims
        #[arg(long)]
        apply: bool,
    },
    /// Mark done, append dated Resolution, warn unchecked ACs
    Close {
        id: String,
        /// Resolution text (what was done)
        #[arg(long)]
        note: Option<String>,
        /// Resolution text (alias for --note, clearer naming)
        #[arg(long, conflicts_with = "note")]
        resolution: Option<String>,
        /// Check specific AC boxes (1-based indices)
        #[arg(long, value_delimiter = ',')]
        ac: Option<Vec<u32>>,
        /// Check all AC boxes at once
        #[arg(long)]
        check_all: bool,
        /// Close past unmet gates; --resolution must say why, and the ticket keeps it
        #[arg(long)]
        force: bool,
        /// Evidence of validation — supply one per validation criterion. Repeatable:
        /// positional items fill criteria in order, or use N=text to target criterion N
        #[arg(long, num_args = 1, action = clap::ArgAction::Append)]
        evidence: Vec<String>,
    },
    /// Retire a ticket without recording it as completed
    Cancel {
        id: String,
        /// Cancellation category (required)
        #[arg(long, value_parser = ["duplicate", "superseded", "obsolete", "wontfix"])]
        reason: Option<String>,
        /// Why this ticket is being retired (required)
        #[arg(long)]
        note: Option<String>,
        /// Replacement ticket (required for duplicate or superseded work)
        #[arg(long)]
        by: Option<String>,
        /// Rewrite dependent edges to the replacement named by --by
        #[arg(long, conflicts_with = "drop_edges")]
        repoint: bool,
        /// Remove dependent blocked_by edges
        #[arg(long)]
        drop_edges: bool,
    },
    /// Reopen cancelled work, or completed work in a feature-gated project
    Reopen { id: String },
    /// Surgical field corrections
    Edit {
        id: String,
        #[arg(long)]
        title: Option<String>,
        /// Replace the body from literal text, @FILE, or - for stdin; notes are preserved
        #[arg(long)]
        body: Option<String>,
        /// Replace ticket tags; repeat or use commas to provide multiple tags, empty clears
        #[arg(long, value_delimiter = ',', action = clap::ArgAction::Append)]
        tags: Option<Vec<String>>,
        /// Add tags after any replacement; repeat or use commas for multiple tags
        #[arg(long = "add-tag", value_delimiter = ',', action = clap::ArgAction::Append)]
        add_tags: Vec<String>,
        /// Remove exact tag values after replacement and additions
        #[arg(long = "remove-tag", value_delimiter = ',', action = clap::ArgAction::Append)]
        remove_tags: Vec<String>,
        #[arg(long)]
        blocked_by: Option<String>,
        /// Set or clear the parent ticket id (empty clears)
        #[arg(long)]
        parent: Option<String>,
        #[arg(long)]
        env: Option<String>,
        #[arg(long)]
        spec: Option<String>,
        #[arg(long)]
        priority: Option<String>,
        #[arg(long)]
        status: Option<String>,
        /// Check acceptance criteria by 1-based index; repeat or comma-separate indices
        #[arg(long, value_delimiter = ',')]
        ac: Option<Vec<u32>>,
        /// Validation criteria (repeatable, replaces existing list)
        #[arg(long = "validation", visible_alias = "vc", num_args = 1, action = clap::ArgAction::Append)]
        validation_criteria: Vec<String>,
        /// Replace allowed agents; pass an empty value to clear
        #[arg(long, value_delimiter = ',', conflicts_with = "exclude_agents")]
        agents: Option<Vec<String>>,
        /// Replace excluded agents; pass an empty value to clear
        #[arg(long, value_delimiter = ',')]
        exclude_agents: Option<Vec<String>>,
    },
    /// Move a ticket to a new id atomically
    Renumber {
        old_id: String,
        new_id: String,
        #[arg(long)]
        file: Option<String>,
    },
    /// Drift-check a plan table; --fix also appends missing tickets. Status mutations sync existing docs/plan.md rows automatically (requires a clean plan).
    SyncPlan {
        /// Render all tickets; stdout by default, or replace an owned region in the explicit file
        #[arg(long, group = "mode", conflicts_with_all = ["strict", "brief"])]
        generate: bool,
        #[arg(long, group = "mode")]
        check: bool,
        #[arg(long, group = "mode")]
        fix: bool,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        brief: bool,
        plan: Option<String>,
    },
    /// Contract + decay findings (JSON, exit 0/1)
    Validate {
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        brief: bool,
        /// Auto-repair fixable issues (quoting, invalid optional fields, status mapping)
        #[arg(long)]
        fix: bool,
        /// Show what --fix would change without writing (requires --fix)
        #[arg(long)]
        dry_run: bool,
    },
    /// Dump tickets as JSON Lines (one object per line); active tag context filters by default
    Query {
        /// Case-insensitive literal substring in title or body
        #[arg(long = "match")]
        text_match: Option<String>,
        /// Require an exact tag (repeat for all-of matching)
        #[arg(long)]
        tag: Vec<String>,
        /// Comma-separated output fields; text uses tab-separated JSON values
        #[arg(long)]
        fields: Option<String>,
        /// Filter by status (open, in_progress, done, backlog, cancelled)
        #[arg(long)]
        status: Option<String>,
        /// Filter by priority (urgent, high, medium, low)
        #[arg(long)]
        priority: Option<String>,
        /// Filter by parent ticket id
        #[arg(long)]
        parent: Option<String>,
        /// Ignore the active tag context and include all tickets
        #[arg(long)]
        all_context: bool,
    },
    /// Show blocked tickets with their blockers
    Blocked,
    /// Open the first web link in a ticket in your browser
    Open {
        /// Ticket id
        id: String,
        /// Print every link instead of opening one
        #[arg(long)]
        list: bool,
    },
    /// Show all direct children and computed progress; parent status is unchanged
    Children {
        /// Parent ticket id (ignores tag context)
        id: String,
    },
    /// Move one unchecked body criterion with linked transfer markers
    MoveAc {
        id: String,
        /// 1-based body criterion index (including checked and moved entries)
        #[arg(long)]
        ac: usize,
        /// Existing receiving ticket id
        #[arg(long)]
        to: String,
    },
    /// Machine-readable feature manifest for agent/automation discovery
    Capabilities,
    /// Resolve and verify the installed Feat provider for this checkout
    FeatureProvider,
    /// Resolve ID collisions with upstream (upstream always wins)
    Rebase {
        /// Show what would be renumbered without changing anything
        #[arg(long)]
        dry_run: bool,
    },
    /// Batch closure quality check (unchecked ACs, TBD resolutions, stale WIP)
    Audit {
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        brief: bool,
        /// Run deep content analysis (evidence quality, template detection)
        #[arg(long)]
        deep: bool,
    },
    /// Read and write user or project configuration
    #[command(after_long_help = config_path_help())]
    Config {
        /// Set a config value in the user config, or project config with --project
        #[arg(long)]
        set: Option<String>,
        /// Get a config value: tkt config --get key
        #[arg(long)]
        get: Option<String>,
        /// Remove a config value (revert to default) from the selected scope
        #[arg(long)]
        unset: Option<String>,
        /// Write with --set or --unset to .tickets/config.toml instead of user config
        #[arg(long)]
        project: bool,
        /// List all config values with sources
        #[arg(long)]
        list: bool,
        /// Show effective project config (.tickets/config.toml) with sources
        #[arg(long)]
        show: bool,
    },
    /// Manage telemetry consent and inspect collected data
    Telemetry {
        /// Enable telemetry (opt in to local recording)
        #[arg(long)]
        enable: bool,
        /// Disable telemetry (opt out)
        #[arg(long)]
        disable: bool,
        /// Show current telemetry status and storage summary
        #[arg(long)]
        status: bool,
        /// Print recent telemetry events
        #[arg(long)]
        show: bool,
        /// Show all events (default: last 20)
        #[arg(long)]
        all: bool,
        /// Delete all local telemetry data
        #[arg(long)]
        clear: bool,
    },
}

fn config_path_help() -> String {
    let path = crate::config::config_file_path()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "unavailable".to_string());
    format!("User configuration file: {path}\nRespects XDG_CONFIG_HOME; otherwise uses the operating system configuration directory.\n\n--set and --unset default to user config. Add --project to write .tickets/config.toml. --get and --list read user config; --show reads project config. Writes are not committed automatically; detached HEAD writes emit a warning.")
}

pub fn run() -> i32 {
    let start = std::time::Instant::now();
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            // Record parse failures in telemetry (agents using wrong syntax)
            // Skip help/version requests — those are intentional, not errors
            use clap::error::ErrorKind;
            let is_error = !matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion);
            if is_error {
                record_parse_error(&start);
            }
            e.exit();
        }
    };
    let cmd_name = command_name(&cli.command);

    crate::QUIET.store(cli.quiet, std::sync::atomic::Ordering::Relaxed);
    let dry_run = cli.dry_run
        || matches!(
            &cli.command,
            Commands::Validate { dry_run: true, .. } | Commands::Rebase { dry_run: true }
        );
    crate::DRY_RUN.store(dry_run, std::sync::atomic::Ordering::Relaxed);
    crate::NO_PUSH.store(cli.no_push, std::sync::atomic::Ordering::Relaxed);
    let json_output = cli
        .output_format
        .as_deref()
        .map(|f| f.eq_ignore_ascii_case("json"))
        .unwrap_or(false);
    crate::JSON_OUTPUT.store(json_output, std::sync::atomic::Ordering::Relaxed);

    // Debug mode setup
    let dbg = crate::telemetry::debug_mode();
    let session = crate::telemetry::generate_session_id();
    let project = std::env::current_dir()
        .ok()
        .and_then(|cwd| crate::git::repo_root(&cwd).ok())
        .map(|root| crate::telemetry::project_slug(&root))
        .unwrap_or_else(|| "unknown".to_string());
    crate::telemetry::debug_event(
        dbg,
        &session,
        &project,
        &format!("session={} project={} cmd={}", session, project, cmd_name),
    );

    // Initialize color mode from --color flag and environment
    crate::color::init(cli.color.as_deref());

    // Extract notable flags before dispatch (command is moved into match)
    let flags = notable_flags(&cli.command);
    let result = (|| -> anyhow::Result<i32> {
        if !matches!(&cli.command, Commands::Config { .. }) {
            crate::config::Config::load().validate()?;
        }
        let current_agent =
            crate::core::AgentId::resolve(cli.agent.as_deref()).map_err(|error| {
                crate::DomainError::new(crate::ErrorKind::Validation, error.to_string())
            })?;
        match cli.command {
            Commands::Done(DoneArgs { week, all_context }) => {
                crate::commands::done::run(week, all_context)
            }
            Commands::Import(ImportArgs {
                repo,
                label,
                validation_criteria,
                ..
            }) => crate::commands::import::run(
                repo.as_deref(),
                label.as_deref(),
                &validation_criteria,
            ),
            Commands::Draft { slug, body } => crate::reservation::draft(&slug, &body),
            Commands::Allocation { init, abandon } => {
                crate::reservation::manage(init, abandon.as_deref())
            }
            Commands::Ready {
                json,
                parent,
                priority,
            } => crate::commands::ready::run(
                json || json_output,
                current_agent.as_ref(),
                parent.as_deref(),
                priority.as_deref(),
            ),
            Commands::Init {
                write,
                target,
                all,
                agent_only,
                write_nudge,
                nudge_action,
            } => crate::commands::init::run(
                write,
                target.as_deref(),
                all,
                agent_only,
                write_nudge,
                nudge_action,
            ),
            Commands::Manual => crate::commands::init::print_manual(),
            Commands::Doctor { path, fix, strict } => {
                crate::commands::doctor::run(path.as_deref(), fix, strict)
            }
            Commands::Lint { check, ids } => crate::commands::lint::run(check, &ids),
            Commands::Migrate {
                from,
                detect,
                confirm,
            } => crate::commands::migrate::run(from.as_deref(), detect, confirm),
            Commands::New(NewArgs {
                slug,
                title,
                body,
                template,
                spec,
                parent,
                env,
                priority,
                status,
                blocked_by,
                validation_criteria,
                tags,
                requires,
                agents,
                exclude_agents,
            }) => crate::commands::new::run(
                &slug,
                title.as_deref(),
                body.as_deref(),
                template.as_deref(),
                spec.as_deref(),
                parent.as_deref(),
                env.as_deref(),
                priority.as_deref(),
                status.as_deref(),
                &blocked_by.unwrap_or_default(),
                &validation_criteria,
                &tags,
                &requires,
                &agents,
                &exclude_agents,
            ),
            Commands::Batch(BatchArgs {
                input: Some(path),
                review,
                ..
            }) => crate::commands::structured::run(&path, review.as_deref()),
            Commands::Batch(BatchArgs {
                input: None,
                review: _,
                items,
                template,
                spec,
                parent,
                env,
                priority,
                status,
                blocked_by,
                validation_criteria,
                tags,
                requires,
                agents,
                exclude_agents,
            }) => crate::commands::batch::run(
                &items,
                template.as_deref(),
                spec.as_deref(),
                parent.as_deref(),
                env.as_deref(),
                priority.as_deref(),
                status.as_deref(),
                &blocked_by.unwrap_or_default(),
                &validation_criteria,
                &tags,
                &requires,
                &agents,
                &exclude_agents,
            ),
            Commands::Context { tags, clear } => crate::commands::context::run(&tags, clear),
            Commands::Claim { id, force } => {
                crate::commands::claim::run(&id, current_agent.as_ref(), force)
            }
            Commands::Close {
                id,
                note,
                resolution,
                ac,
                check_all,
                force,
                evidence,
            } => {
                let text = resolution.or(note);
                crate::commands::close::run(
                    &id,
                    text.as_deref(),
                    &ac.unwrap_or_default(),
                    check_all,
                    force,
                    &evidence,
                )
            }
            Commands::Cancel {
                id,
                reason,
                note,
                by,
                repoint,
                drop_edges,
            } => crate::commands::cancel::run(
                &id,
                reason.as_deref(),
                note.as_deref(),
                by.as_deref(),
                repoint,
                drop_edges,
            ),
            Commands::Reopen { id } => crate::commands::reopen::run(&id),
            Commands::Assign { ids, to, force } => {
                crate::commands::assign::run(&ids, Some(&to), current_agent.as_ref(), force)
            }
            Commands::Unassign { ids, force } => {
                crate::commands::assign::run(&ids, None, current_agent.as_ref(), force)
            }
            Commands::Unclaim {
                ids,
                older_than,
                apply,
            } => crate::commands::unclaim::run(&ids, &older_than, apply, current_agent.as_ref()),
            Commands::Undo => crate::commands::undo::run(),
            Commands::Note(NoteArgs { ids, append }) => {
                crate::commands::note::run(&ids, &append, current_agent.as_ref())
            }
            Commands::Edit {
                id,
                title,
                body,
                tags,
                add_tags,
                remove_tags,
                blocked_by,
                parent,
                env,
                spec,
                priority,
                status,
                ac,
                validation_criteria,
                agents,
                exclude_agents,
            } => crate::commands::edit::run(
                &id,
                title.as_deref(),
                body.as_deref(),
                tags.as_deref(),
                &add_tags,
                &remove_tags,
                blocked_by.as_deref(),
                parent.as_deref(),
                env.as_deref(),
                spec.as_deref(),
                priority.as_deref(),
                status.as_deref(),
                &ac.unwrap_or_default(),
                if validation_criteria.is_empty() {
                    None
                } else {
                    Some(&validation_criteria)
                },
                agents.as_deref(),
                exclude_agents.as_deref(),
            ),
            Commands::Renumber {
                old_id,
                new_id,
                file,
            } => crate::commands::renumber::run(&old_id, &new_id, file.as_deref()),
            Commands::SyncPlan {
                generate,
                check,
                fix,
                strict,
                brief,
                plan,
            } => {
                if generate {
                    crate::commands::plan_projection::run(plan.as_deref())
                } else {
                    crate::commands::sync_plan::run(check, fix, strict, brief, plan.as_deref())
                }
            }
            Commands::Validate {
                strict,
                brief,
                fix,
                dry_run,
            } => {
                if fix || dry_run {
                    crate::commands::validate::run_with_fix(strict, brief, dry_run)
                } else {
                    crate::commands::validate::run(strict, brief)
                }
            }
            Commands::Query {
                text_match,
                tag,
                fields,
                status,
                priority,
                parent,
                all_context,
            } => crate::commands::query::run(
                status.as_deref(),
                priority.as_deref(),
                parent.as_deref(),
                all_context,
                text_match.as_deref(),
                &tag,
                fields.as_deref(),
            ),
            Commands::Blocked => crate::commands::blocked::run(),
            Commands::Open { id, list } => crate::commands::open::run(&id, list),
            Commands::Children { id } => crate::commands::children::run(&id),
            Commands::MoveAc { id, ac, to } => crate::commands::move_ac::run(&id, ac, &to),
            Commands::Hooks { action } => crate::commands::hooks::run(action),
            Commands::FeatureProvider => crate::features::resolve(),
            Commands::Capabilities => crate::commands::capabilities::run(),
            Commands::Rebase { dry_run } => crate::commands::rebase::run(
                dry_run || crate::DRY_RUN.load(std::sync::atomic::Ordering::Relaxed),
            ),
            Commands::Audit {
                strict,
                brief,
                deep,
            } => crate::commands::audit::run(strict, brief, deep),
            Commands::Config {
                set,
                get,
                unset,
                project,
                list,
                show,
            } => crate::commands::config::run(
                set.as_deref(),
                get.as_deref(),
                unset.as_deref(),
                project,
                list,
                show,
            ),
            Commands::Telemetry {
                enable,
                disable,
                status,
                show,
                all,
                clear,
            } => crate::commands::telemetry::run(enable, disable, status, show, all, clear),
        }
    })();
    let (exit_code, error_kind, json_error) = match result {
        Ok(code) => (code, None, None),
        Err(e) => {
            if let Some(de) = e.downcast_ref::<crate::DomainError>() {
                let code = de.kind.exit_code();
                eprintln!("tkt: {} {}", crate::color::sym_err(), de.message);
                if let Some(hint) = &de.hint {
                    eprintln!("  hint: {}", hint);
                }
                let envelope = crate::JSON_OUTPUT
                    .load(std::sync::atomic::Ordering::Relaxed)
                    .then(|| json_error_envelope(de));
                (code, Some(de.kind.as_str()), envelope)
            } else {
                eprintln!("tkt: {} crash: {:#}", crate::color::sym_err(), e);
                let envelope = crate::JSON_OUTPUT
                    .load(std::sync::atomic::Ordering::Relaxed)
                    .then(|| {
                        format!(
                        "{{\"ok\":false,\"error\":{{\"kind\":\"io\",\"message\":{}}},\"exit_code\":2}}",
                        json_escape(&format!("{e:#}"))
                    )
                    });
                (2, Some("io"), envelope)
            }
        }
    };

    // Record telemetry event (silently — never affects CLI behavior)
    record_telemetry(
        &cmd_name,
        exit_code,
        start.elapsed().as_millis() as u64,
        error_kind,
        flags,
    );

    crate::telemetry::debug_event(
        dbg,
        &session,
        &project,
        &format!(
            "exit={} duration={:.1}s",
            exit_code,
            start.elapsed().as_secs_f64()
        ),
    );

    // This must be the final stderr line: agents can safely parse
    // `stderr.lines().last()` when requesting JSON output.
    if let Some(envelope) = json_error {
        eprintln!("{}", envelope);
    }

    exit_code
}

// --- Telemetry helpers ---

fn command_name(cmd: &Commands) -> String {
    match cmd {
        Commands::Done(..) => "done",
        Commands::Import(..) => "import",
        Commands::Note(..) => "note",
        Commands::Undo => "undo",
        Commands::Assign { .. } => "assign",
        Commands::Unassign { .. } => "unassign",
        Commands::Unclaim { .. } => "unclaim",
        Commands::Manual => "manual",
        Commands::Draft { .. } => "draft",
        Commands::Allocation { .. } => "allocation",
        Commands::Ready { .. } => "ready",
        Commands::Init { .. } => "init",
        Commands::Doctor { .. } => "doctor",
        Commands::Lint { .. } => "lint",
        Commands::Migrate { .. } => "migrate",
        Commands::New(..) => "new",
        Commands::Batch(..) => "batch",
        Commands::Claim { .. } => "claim",
        Commands::Close { .. } => "close",
        Commands::Cancel { .. } => "cancel",
        Commands::Reopen { .. } => "reopen",
        Commands::Context { .. } => "context",
        Commands::Edit { .. } => "edit",
        Commands::Renumber { .. } => "renumber",
        Commands::SyncPlan { .. } => "sync-plan",
        Commands::Validate { .. } => "validate",
        Commands::Query { .. } => "query",
        Commands::Blocked => "blocked",
        Commands::Open { .. } => "open",
        Commands::Children { .. } => "children",
        Commands::MoveAc { .. } => "move-ac",
        Commands::Hooks { .. } => "hooks",
        Commands::Capabilities => "capabilities",
        Commands::FeatureProvider => "feature-provider",
        Commands::Rebase { .. } => "rebase",
        Commands::Audit { .. } => "audit",
        Commands::Config { .. } => "config",
        Commands::Telemetry { .. } => "telemetry",
    }
    .to_string()
}

/// Extract names of notable flags that were explicitly provided.
/// Never includes flag values — just names. Sorted alphabetically.
fn notable_flags(cmd: &Commands) -> Vec<&'static str> {
    let mut flags = Vec::new();

    match cmd {
        Commands::Done(DoneArgs { week, all_context }) => {
            if *week {
                flags.push("week");
            }
            if *all_context {
                flags.push("all_context");
            }
        }
        Commands::Import(..) => flags.push("github"),
        Commands::Note(..) => flags.push("append"),
        Commands::New(NewArgs {
            parent,
            spec,
            env,
            priority,
            status,
            blocked_by,
            validation_criteria,
            tags,
            requires,
            ..
        }) => {
            if blocked_by.is_some() {
                flags.push("blocked-by");
            }
            if env.is_some() {
                flags.push("env");
            }
            if parent.is_some() {
                flags.push("parent");
            }
            if priority.is_some() {
                flags.push("priority");
            }
            if !requires.is_empty() {
                flags.push("requires");
            }
            if spec.is_some() {
                flags.push("spec");
            }
            if status.is_some() {
                flags.push("status");
            }
            if !tags.is_empty() {
                flags.push("tags");
            }
            if !validation_criteria.is_empty() {
                flags.push("validation");
            }
        }
        Commands::Batch(BatchArgs {
            parent,
            spec,
            env,
            priority,
            status,
            blocked_by,
            validation_criteria,
            tags,
            requires,
            ..
        }) => {
            if blocked_by.is_some() {
                flags.push("blocked-by");
            }
            if env.is_some() {
                flags.push("env");
            }
            if parent.is_some() {
                flags.push("parent");
            }
            if priority.is_some() {
                flags.push("priority");
            }
            if !requires.is_empty() {
                flags.push("requires");
            }
            if spec.is_some() {
                flags.push("spec");
            }
            if status.is_some() {
                flags.push("status");
            }
            if !tags.is_empty() {
                flags.push("tags");
            }
            if !validation_criteria.is_empty() {
                flags.push("validation");
            }
        }
        Commands::Close {
            note,
            resolution,
            ac,
            check_all,
            force,
            evidence,
            ..
        } => {
            if ac.is_some() {
                flags.push("ac");
            }
            if *check_all {
                flags.push("check-all");
            }
            if !evidence.is_empty() {
                flags.push("evidence");
            }
            if *force {
                flags.push("force");
            }
            if note.is_some() {
                flags.push("note");
            }
            if resolution.is_some() {
                flags.push("resolution");
            }
        }
        Commands::Cancel {
            by,
            drop_edges,
            repoint,
            ..
        } => {
            if by.is_some() {
                flags.push("by");
            }
            if *drop_edges {
                flags.push("drop-edges");
            }
            flags.push("note");
            if *repoint {
                flags.push("repoint");
            }
            flags.push("reason");
        }
        Commands::Edit {
            title,
            tags,
            add_tags,
            remove_tags,
            blocked_by,
            parent,
            env,
            spec,
            priority,
            status,
            ac,
            validation_criteria,
            ..
        } => {
            if ac.is_some() {
                flags.push("ac");
            }
            if blocked_by.is_some() {
                flags.push("blocked-by");
            }
            if env.is_some() {
                flags.push("env");
            }
            if parent.is_some() {
                flags.push("parent");
            }
            if priority.is_some() {
                flags.push("priority");
            }
            if spec.is_some() {
                flags.push("spec");
            }
            if status.is_some() {
                flags.push("status");
            }
            if tags.is_some() {
                flags.push("tags");
            }
            if !add_tags.is_empty() {
                flags.push("add-tag");
            }
            if !remove_tags.is_empty() {
                flags.push("remove-tag");
            }
            if title.is_some() {
                flags.push("title");
            }
            if !validation_criteria.is_empty() {
                flags.push("validation");
            }
        }
        Commands::Validate {
            strict, brief, fix, ..
        } => {
            if *brief {
                flags.push("brief");
            }
            if *fix {
                flags.push("fix");
            }
            if *strict {
                flags.push("strict");
            }
        }
        Commands::Audit {
            strict,
            brief,
            deep,
        } => {
            if *brief {
                flags.push("brief");
            }
            if *deep {
                flags.push("deep");
            }
            if *strict {
                flags.push("strict");
            }
        }
        Commands::Query {
            text_match,
            tag,
            fields,
            status,
            priority,
            parent,
            all_context,
        } => {
            if text_match.is_some() {
                flags.push("match");
            }
            if !tag.is_empty() {
                flags.push("tag");
            }
            if fields.is_some() {
                flags.push("fields");
            }
            if parent.is_some() {
                flags.push("parent");
            }
            if priority.is_some() {
                flags.push("priority");
            }
            if status.is_some() {
                flags.push("status");
            }
            if *all_context {
                flags.push("all-context");
            }
        }
        Commands::SyncPlan {
            generate,
            check,
            fix,
            strict,
            brief,
            ..
        } => {
            if *generate {
                flags.push("generate");
            }
            if *brief {
                flags.push("brief");
            }
            if *check {
                flags.push("check");
            }
            if *fix {
                flags.push("fix");
            }
            if *strict {
                flags.push("strict");
            }
        }
        Commands::Ready {
            json,
            parent,
            priority,
        } => {
            if *json {
                flags.push("json");
            }
            if parent.is_some() {
                flags.push("parent");
            }
            if priority.is_some() {
                flags.push("priority");
            }
        }
        Commands::Open { list, .. } => {
            if *list {
                flags.push("list");
            }
        }
        // Commands with no notable optional flags
        Commands::Claim { .. }
        | Commands::Undo
        | Commands::Assign { .. }
        | Commands::Unassign { .. }
        | Commands::Unclaim { .. }
        | Commands::Blocked
        | Commands::Children { .. }
        | Commands::MoveAc { .. }
        | Commands::Hooks { .. }
        | Commands::Capabilities
        | Commands::FeatureProvider
        | Commands::Manual
        | Commands::Context { .. }
        | Commands::Migrate { .. }
        | Commands::Renumber { .. }
        | Commands::Reopen { .. }
        | Commands::Rebase { .. }
        | Commands::Config { .. }
        | Commands::Draft { .. }
        | Commands::Allocation { .. }
        | Commands::Init { .. }
        | Commands::Doctor { .. }
        | Commands::Lint { .. } => {}
        Commands::Telemetry { all, .. } => {
            if *all {
                flags.push("all");
            }
        }
    }

    // Global --dry-run flag (applies to all commands)
    if crate::DRY_RUN.load(std::sync::atomic::Ordering::Relaxed) {
        flags.push("dry-run");
    }

    // flags are already inserted alphabetically due to match arm ordering
    flags
}

/// Record a telemetry event for parse/syntax errors (clap rejection path).
/// Called when clap rejects input before dispatch. We can't know the exact command
/// or flags — just that something failed to parse.
fn record_parse_error(start: &std::time::Instant) {
    use crate::telemetry;

    let (consent, _) = telemetry::check_consent();
    if consent != telemetry::Consent::Enabled {
        return;
    }

    let project = std::env::current_dir()
        .ok()
        .and_then(|cwd| crate::git::repo_root(&cwd).ok())
        .map(|root| telemetry::project_slug(&root))
        .unwrap_or_else(|| "unknown".to_string());

    static SESSION: std::sync::LazyLock<String> =
        std::sync::LazyLock::new(telemetry::generate_session_id);

    let event = telemetry::Event {
        ts: telemetry::iso_timestamp(),
        session: SESSION.clone(),
        project,
        cmd: "?".to_string(),
        exit_code: 2,
        duration_ms: start.elapsed().as_millis() as u64,
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: telemetry::os_string().to_string(),
        arch: telemetry::arch_string().to_string(),
        error_kind: Some("parse"),
        flags: vec![],
        result_count: None,
    };

    telemetry::record_event(&event);
}

fn record_telemetry(
    cmd: &str,
    exit_code: i32,
    duration_ms: u64,
    error_kind: Option<&'static str>,
    flags: Vec<&'static str>,
) {
    use crate::telemetry;

    let (consent, _) = telemetry::check_consent();
    if consent != telemetry::Consent::Enabled {
        return;
    }

    // Derive project slug from current repo (best effort)
    let project = std::env::current_dir()
        .ok()
        .and_then(|cwd| crate::git::repo_root(&cwd).ok())
        .map(|root| telemetry::project_slug(&root))
        .unwrap_or_else(|| "unknown".to_string());

    // Use a process-stable session ID (generated once per invocation via LazyLock)
    static SESSION: std::sync::LazyLock<String> =
        std::sync::LazyLock::new(telemetry::generate_session_id);

    let event = telemetry::Event {
        ts: telemetry::iso_timestamp(),
        session: SESSION.clone(),
        project,
        cmd: cmd.to_string(),
        exit_code,
        duration_ms,
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: telemetry::os_string().to_string(),
        arch: telemetry::arch_string().to_string(),
        error_kind,
        flags,
        result_count: {
            let rc = crate::RESULT_COUNT.load(std::sync::atomic::Ordering::Relaxed);
            if rc >= 0 {
                Some(rc as u32)
            } else {
                None
            }
        },
    };

    telemetry::record_event(&event);
}

/// Build the structured JSON error envelope emitted as the final stderr line.
fn json_error_envelope(de: &crate::DomainError) -> String {
    let hint_part = match &de.hint {
        Some(h) => format!(",\"hint\":{}", json_escape(h)),
        None => String::new(),
    };
    let envelope = format!(
        "{{\"ok\":false,\"error\":{{\"kind\":\"{}\",\"message\":{}{}}},\"exit_code\":{}}}",
        de.kind.as_str(),
        json_escape(&de.message),
        hint_part,
        de.kind.exit_code()
    );
    envelope
}

/// Escape a string as a JSON string literal (with quotes).
pub(crate) fn json_escape(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| format!("\"{}\"", s))
}

/// Emit a structured JSON success envelope to stdout.
pub(crate) fn emit_json_success(result: &str) {
    println!(
        "{}",
        crate::mutation::with_branch(serde_json::json!({"ok": true, "result": result}))
    );
}

/// Emit the success envelope with advisory hints, which never change the exit code.
pub(crate) fn emit_json_success_with_hints(result: &str, hints: &[crate::nudge::Hint]) {
    let mut envelope = serde_json::json!({"ok": true, "result": result});
    if !hints.is_empty() {
        envelope["hints"] = hints
            .iter()
            .map(|h| {
                serde_json::json!({
                    "code": h.code,
                    "message": h.message,
                    "suggested_command": h.suggested_command,
                    "disable": h.disable,
                })
            })
            .collect();
    }
    println!("{}", crate::mutation::with_branch(envelope));
}

/// Emit a creation success envelope with its final ticket identity and advisory hints.
/// Hints are advisory only — presence never changes the exit code.
pub(crate) fn emit_json_created_with_hints(
    result: &str,
    id: &str,
    path: &str,
    hints: &[crate::nudge::Hint],
) {
    emit_creation(result, id, path, hints, None);
}
pub(crate) fn emit_creation(
    result: &str,
    id: &str,
    path: &str,
    hints: &[crate::nudge::Hint],
    features: Option<serde_json::Value>,
) {
    let mut hint_part = if hints.is_empty() {
        String::new()
    } else {
        let arr: Vec<String> = hints.iter().map(|h| h.to_json()).collect();
        format!(",\"hints\":[{}]", arr.join(","))
    };
    println!(
        "{{\"ok\":true,\"result\":{},\"id\":{},\"path\":{}{}}}",
        json_escape(result),
        json_escape(id),
        json_escape(path),
        {
            if let Some(f) = features {
                hint_part.push_str(&format!(",\"features\":{f}"));
            }
            if let Some(a) = crate::reservation::published() {
                hint_part.push_str(&format!(",\"allocation\":{a}"));
            }
            hint_part
        }
    );
}
