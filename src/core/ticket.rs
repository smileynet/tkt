use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use anyhow::{bail, Context, Result};
use regex::Regex;

// --- Constants ---

pub const STATUS_VALUES: &[&str] = &["open", "in_progress", "done", "backlog", "cancelled"];
/// Resolution markers that `close` writes and `audit` reads.
pub const UNPROVEN_MARK: &str = "✗";
pub const FORCED_CLOSE_PREFIX: &str = "Forced past: ";

pub const CANCELLATION_REASONS: &[&str] = &["duplicate", "superseded", "obsolete", "wontfix"];
pub const ENV_VALUES: &[&str] = &["corp", "personal", "either"];

// --- Compiled regex patterns ---

static RE_FM_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([A-Za-z_][A-Za-z0-9_-]*)\s*:(.*)$").unwrap());
static RE_NUMERIC_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)(.*)$").unwrap());
static RE_FILENAME_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)-").unwrap());
static RE_AGENT_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9-]*$").unwrap());

// --- Enums ---

/// Ticket lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Backlog,
    Open,
    InProgress,
    Done,
    Cancelled,
}

impl Status {
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "backlog" => Ok(Status::Backlog),
            "open" => Ok(Status::Open),
            "in_progress" => Ok(Status::InProgress),
            "done" => Ok(Status::Done),
            "cancelled" => Ok(Status::Cancelled),
            other => bail!(
                "invalid status {:?} (expected backlog/open/in_progress/done/cancelled)",
                other
            ),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Backlog => "backlog",
            Status::Open => "open",
            Status::InProgress => "in_progress",
            Status::Done => "done",
            Status::Cancelled => "cancelled",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Done | Self::Cancelled)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CancellationRecord {
    pub reason: Option<String>,
    pub by: Option<String>,
    pub note: Option<String>,
    pub date: Option<String>,
}

pub fn cancellation_record(body: &str) -> Option<CancellationRecord> {
    let mut current = None;
    let mut in_section = false;
    for line in body.lines() {
        if line.starts_with("## ") {
            in_section = line.trim() == "## Cancellation";
            if in_section {
                current = Some(CancellationRecord::default());
            }
            continue;
        }
        if !in_section {
            continue;
        }
        let Some(record) = current.as_mut() else {
            continue;
        };
        if let Some(value) = line.strip_prefix("- Reason: ") {
            record.reason = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("- By: ") {
            record.by = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("- Note: ") {
            record.note = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("- Date: ") {
            record.date = Some(value.trim().to_string());
        }
    }
    current
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Environment filter for tickets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Env {
    Corp,
    Personal,
    Either,
}

impl Env {
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "corp" => Ok(Env::Corp),
            "personal" => Ok(Env::Personal),
            "either" => Ok(Env::Either),
            other => bail!("invalid env {:?} (expected corp/personal/either)", other),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Env::Corp => "corp",
            Env::Personal => "personal",
            Env::Either => "either",
        }
    }
}

impl std::fmt::Display for Env {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Ticket priority level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    Urgent,
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AgentId(String);

impl AgentId {
    pub fn parse(value: &str) -> Result<Self> {
        if !RE_AGENT_ID.is_match(value) {
            bail!("invalid agent id {:?} (expected a lowercase slug)", value);
        }
        Ok(Self(value.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Invocation identity is deliberately independent of machine/user configuration.
    pub fn resolve(cli: Option<&str>) -> Result<Option<Self>> {
        let env = std::env::var("TKT_AGENT")
            .ok()
            .filter(|value| !value.is_empty());
        cli.or(env.as_deref()).map(Self::parse).transpose()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonEmptyAgentSet(BTreeSet<AgentId>);

impl NonEmptyAgentSet {
    fn from_values(values: &[String], path: &Path) -> Result<Self> {
        if values.is_empty() {
            bail!("{}: agents must not be an empty list", path.display());
        }
        let mut set = BTreeSet::new();
        for value in values {
            let id = AgentId::parse(value)
                .map_err(|error| anyhow::anyhow!("{}: agents: {}", path.display(), error))?;
            if !set.insert(id) {
                bail!("{}: duplicate agent id {:?}", path.display(), value);
            }
        }
        Ok(Self(set))
    }

    pub fn contains(&self, agent: &AgentId) -> bool {
        self.0.contains(agent)
    }

    pub fn iter(&self) -> impl Iterator<Item = &AgentId> {
        self.0.iter()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentEligibility {
    Any,
    AnyOf(NonEmptyAgentSet),
    AnyExcept(NonEmptyAgentSet),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentEligibilityMismatch {
    IdentityRequired,
    NotInAllowList,
    ExplicitlyExcluded,
}

impl AgentEligibility {
    fn parse(raw: Option<&str>, path: &Path) -> Result<Self> {
        let Some(raw) = raw else { return Ok(Self::Any) };
        let raw = raw.trim();
        let values: Vec<&str> = if let Some(inner) =
            raw.strip_prefix('[').and_then(|s| s.strip_suffix(']'))
        {
            if inner.trim().is_empty() {
                bail!(
                    "{}: agents must not be empty; omit the field to allow any agent",
                    path.display()
                );
            }
            inner.split(',').map(str::trim).collect()
        } else if raw.starts_with('-') {
            raw.lines()
                .map(|line| {
                    line.trim().strip_prefix('-').map(str::trim).ok_or_else(|| {
                        anyhow::anyhow!("{}: agents must be a list of agent ids", path.display())
                    })
                })
                .collect::<Result<_>>()?
        } else {
            bail!(
                "{}: agents must be a list; use agents: [\"codex\"] or omit the field",
                path.display()
            );
        };
        let entries: Vec<String> = values.into_iter().map(yaml_scalar_decode).collect();
        let excluded = entries[0].starts_with('!');
        if entries
            .iter()
            .any(|value| value.starts_with('!') != excluded)
        {
            bail!(
                "{}: agents must all be allowed names or all be !excluded names",
                path.display()
            );
        }
        let names: Vec<String> = entries
            .iter()
            .map(|value| value.strip_prefix('!').unwrap_or(value).to_string())
            .collect();
        let set = NonEmptyAgentSet::from_values(&names, path)?;
        Ok(if excluded {
            Self::AnyExcept(set)
        } else {
            Self::AnyOf(set)
        })
    }

    pub fn check(&self, agent: Option<&AgentId>) -> Result<(), AgentEligibilityMismatch> {
        match (self, agent) {
            (Self::Any, _) => Ok(()),
            (Self::AnyOf(_), None) | (Self::AnyExcept(_), None) => {
                Err(AgentEligibilityMismatch::IdentityRequired)
            }
            (Self::AnyOf(agents), Some(agent)) if !agents.contains(agent) => {
                Err(AgentEligibilityMismatch::NotInAllowList)
            }
            (Self::AnyExcept(agents), Some(agent)) if agents.contains(agent) => {
                Err(AgentEligibilityMismatch::ExplicitlyExcluded)
            }
            (Self::AnyOf(_), Some(_)) | (Self::AnyExcept(_), Some(_)) => Ok(()),
        }
    }

    pub fn allow(values: &[String]) -> Result<Self> {
        Ok(Self::AnyOf(NonEmptyAgentSet::from_values(
            values,
            Path::new("--agents"),
        )?))
    }

    pub fn exclude(values: &[String]) -> Result<Self> {
        Ok(Self::AnyExcept(NonEmptyAgentSet::from_values(
            values,
            Path::new("--exclude-agents"),
        )?))
    }

    pub fn signed_values(&self) -> Vec<String> {
        match self {
            Self::Any => Vec::new(),
            Self::AnyOf(agents) => agents.iter().map(|id| id.as_str().to_string()).collect(),
            Self::AnyExcept(agents) => agents
                .iter()
                .map(|id| format!("!{}", id.as_str()))
                .collect(),
        }
    }
}

impl Priority {
    pub fn as_str(&self) -> &'static str {
        match self {
            Priority::Urgent => "urgent",
            Priority::High => "high",
            Priority::Medium => "medium",
            Priority::Low => "low",
        }
    }

    /// Numeric sort key: lower = higher priority.
    pub fn sort_key(&self) -> u8 {
        match self {
            Priority::Urgent => 0,
            Priority::High => 1,
            Priority::Medium => 2,
            Priority::Low => 3,
        }
    }

    /// Parse a priority string. Returns None for unknown values (lenient).
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().trim_matches('"') {
            "urgent" => Some(Priority::Urgent),
            "high" => Some(Priority::High),
            "medium" => Some(Priority::Medium),
            "low" => Some(Priority::Low),
            _ => None,
        }
    }
}

impl std::fmt::Display for Priority {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

// --- AC types ---

/// Specifies which acceptance criteria boxes to check.
pub enum AcSelection<'a> {
    /// Check all unchecked boxes.
    All,
    /// Check specific 1-based indices.
    Indices(&'a [u32]),
}

/// Stats about acceptance criteria state after a check operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcStats {
    pub checked: usize,
    pub unchecked: usize,
    pub total: usize,
}

// --- Compiled regex for AC manipulation ---

static RE_UNCHECKED_AC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"- \[ \]").unwrap());
static RE_CHECKED_AC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)- \[x\]").unwrap());

// --- TicketFile ---

/// Raw frontmatter editor. Preserves field ordering and unknown fields for surgical edits.
#[derive(Debug, Clone)]
pub struct TicketFile {
    pub path: PathBuf,
    /// Ordered frontmatter entries: (key, raw_value) — key="" for blank lines.
    pub fm: Vec<(String, String)>,
    /// Everything after the closing --- fence.
    pub body: String,
    pub(crate) original: String,
}

impl TicketFile {
    /// Parse a ticket file from disk.
    pub fn parse(path: &Path) -> Result<Self> {
        let content =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Self::parse_str(&content, path)
    }

    /// Parse from a string (for testing).
    pub fn parse_str(content: &str, path: &Path) -> Result<Self> {
        let original = content.to_owned();
        // Strip a leading UTF-8 BOM (YAML 1.2 §5.2: a conforming parser strips it).
        // Some Windows editors add it, which would otherwise hide the opening fence.
        let content = content.strip_prefix('\u{FEFF}').unwrap_or(content);
        let lines: Vec<&str> = content.split('\n').collect();

        if lines.is_empty() || !is_fence(lines[0]) {
            bail!("{}: no opening frontmatter fence on line 1", path.display());
        }

        let key_re = &*RE_FM_KEY;
        let mut fm: Vec<(String, String)> = Vec::new();
        let mut key_lines: HashMap<String, usize> = HashMap::new();
        let mut close_idx = None;

        for (i, line) in lines.iter().enumerate().skip(1) {
            if is_fence(line) {
                close_idx = Some(i);
                break;
            }
            if let Some(caps) = key_re.captures(line) {
                let key = caps[1].to_string();
                if let Some(first_line) = key_lines.insert(key.clone(), i + 1) {
                    bail!(
                        "{}: duplicate frontmatter key {:?} on line {} (first declared on line {})",
                        path.display(),
                        key,
                        i + 1,
                        first_line
                    );
                }
                fm.push((key, caps[2].to_string()));
            } else if line.trim_start().starts_with('#') {
                // Comment line (YAML 1.2 §6.6): tolerate so the ticket isn't ejected.
                // Stored as an empty-key passthrough (like blank lines) — preserved by
                // serialize, dropped by lint's canonical rewrite (comments are non-data).
                fm.push((String::new(), (*line).to_string()));
            } else if (line.starts_with(' ') || line.starts_with('\t')) && !fm.is_empty() {
                // A comment can appear between block-style continuation lines; it is
                // non-data, so continue the preceding real field rather than the
                // empty-key comment passthrough entry.
                let last = fm
                    .iter_mut()
                    .rev()
                    .find(|(key, _)| !key.is_empty())
                    .unwrap();
                last.1.push('\n');
                last.1.push_str(line);
            } else if line.trim().is_empty() {
                fm.push((String::new(), (*line).to_string()));
            } else {
                bail!(
                    "{}: unparseable frontmatter line {}: {:?}",
                    path.display(),
                    i + 1,
                    line
                );
            }
        }

        let close_idx = close_idx
            .ok_or_else(|| anyhow::anyhow!("{}: no closing frontmatter fence", path.display()))?;

        for req in &["id", "title", "status", "blocked_by"] {
            if !fm.iter().any(|(k, _)| k == req) {
                bail!("{}: missing required field: {}", path.display(), req);
            }
        }

        let body = lines[close_idx + 1..].join("\n");

        Ok(TicketFile {
            path: path.to_owned(),
            fm,
            body,
            original,
        })
    }

    /// Get a field's trimmed value.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fm
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.trim())
    }

    /// Set a field value (raw text). Replaces if exists, appends if not.
    pub fn set_field(&mut self, key: &str, value: &str) {
        for (k, v) in self.fm.iter_mut() {
            if k == key {
                *v = format!(" {}", value);
                return;
            }
        }
        self.fm.push((key.to_string(), format!(" {}", value)));
    }

    /// Remove a field entirely (for clearing optional fields).
    pub fn remove_field(&mut self, key: &str) {
        self.fm.retain(|(k, _)| k != key);
    }

    // --- Typed mutation methods ---

    /// Set the ticket status (typed — no raw strings in callers).
    pub fn set_status(&mut self, status: Status) {
        self.set_field("status", status.as_str());
    }

    pub fn set_assignee(&mut self, assignee: Option<&AgentId>) {
        match assignee {
            Some(agent) => self.set_field(
                "assignee",
                &format!("\"{}\"", yaml_scalar_escape(agent.as_str())),
            ),
            None => self.remove_field("assignee"),
        }
    }

    /// Set the blocked_by array (handles YAML formatting internally).
    pub fn set_blocked_by(&mut self, ids: &[impl AsRef<str>]) {
        let formatted = ids
            .iter()
            .map(|d| format!("\"{}\"", yaml_scalar_escape(d.as_ref())))
            .collect::<Vec<_>>()
            .join(", ");
        self.set_field("blocked_by", &format!("[{}]", formatted));
    }

    /// Set the parent ticket id.
    #[allow(dead_code)] // Consumed by the parent CLI work in ticket 196.
    pub fn set_parent(&mut self, parent: &str) {
        self.set_field("parent", &format!("\"{}\"", yaml_scalar_escape(parent)));
    }

    /// Remove the parent ticket id.
    #[allow(dead_code)] // Consumed by the parent CLI work in ticket 196.
    pub fn remove_parent(&mut self) {
        self.remove_field("parent");
    }

    /// Set or clear the priority field.
    pub fn set_priority(&mut self, priority: Option<Priority>) {
        match priority {
            Some(p) => self.set_field("priority", p.as_str()),
            None => self.remove_field("priority"),
        }
    }

    /// Set or clear the env field.
    pub fn set_env(&mut self, env: Option<Env>) {
        match env {
            Some(e) => self.set_field("env", e.as_str()),
            None => self.remove_field("env"),
        }
    }

    /// Set or clear the validation_criteria field (multi-line YAML list format).
    pub fn set_validation_criteria(&mut self, criteria: &[impl AsRef<str>]) {
        if criteria.is_empty() {
            self.remove_field("validation_criteria");
            return;
        }
        let lines = criteria
            .iter()
            .map(|c| format!("\n  - \"{}\"", yaml_scalar_escape(c.as_ref())))
            .collect::<String>();
        self.set_field("validation_criteria", &lines);
    }

    pub fn set_agent_eligibility(&mut self, eligibility: &AgentEligibility) {
        let values = eligibility.signed_values();
        if values.is_empty() {
            self.remove_field("agents");
            return;
        }
        let formatted = values
            .iter()
            .map(|value| format!("\"{}\"", yaml_scalar_escape(value)))
            .collect::<Vec<_>>()
            .join(", ");
        self.set_field("agents", &format!("[{}]", formatted));
    }

    /// Replace the specification body while preserving the existing note suffix exactly.
    pub fn replace_body_preserving_notes(&mut self, replacement: &str) {
        if let Some(notes) = crate::core::note_suffix(&self.body) {
            self.body = format!("{}\n\n{}", replacement.trim_end(), notes);
        } else {
            self.body = replacement.to_string();
        }
    }

    /// Append a resolution section to the body (idempotent — skips if already present).
    pub fn append_resolution(&mut self, date: &str, note: &str, spike_branch: Option<&str>) {
        if crate::core::resolution_section_range(&self.body).is_some() {
            return;
        }
        let branch_note = spike_branch
            .map(|b| format!("\n\nSpike branch: {}", b))
            .unwrap_or_default();
        self.body = format!(
            "{}\n\n## Resolution ({})\n\n{}{}\n",
            self.body.trim_end(),
            date,
            note,
            branch_note
        );
    }

    pub fn append_cancellation(&mut self, date: &str, reason: &str, by: Option<&str>, note: &str) {
        let by = by.map(|id| format!("- By: {id}\n")).unwrap_or_default();
        self.body = format!(
            "{}\n\n## Cancellation\n\n- Reason: {}\n{}- Note: {}\n- Date: {}\n",
            self.body.trim_end(),
            reason,
            by,
            note,
            date
        );
    }

    /// Check acceptance criteria boxes. Returns stats about the final state.
    pub fn check_acs(&mut self, selection: AcSelection) -> AcStats {
        let range = match crate::core::ac_section_range(&self.body) {
            Some(r) => r,
            None => {
                return AcStats {
                    checked: 0,
                    unchecked: 0,
                    total: 0,
                };
            }
        };

        match selection {
            AcSelection::All => {
                let section = self.body[range.clone()].replace("- [ ]", "- [x]");
                self.body.replace_range(range.clone(), &section);
            }
            AcSelection::Indices(indices) => {
                let section = &self.body[range.clone()];
                let offsets: Vec<(usize, usize)> = RE_UNCHECKED_AC
                    .find_iter(section)
                    .map(|m| (range.start + m.start(), range.start + m.end()))
                    .collect();
                // Apply in reverse order to preserve offsets
                for &idx in indices.iter().rev() {
                    let i = (idx as usize).saturating_sub(1);
                    if i < offsets.len() {
                        let (abs_start, abs_end) = offsets[i];
                        self.body.replace_range(abs_start..abs_end, "- [x]");
                    }
                }
            }
        }

        // Compute final stats
        self.ac_stats()
    }

    /// Get current acceptance criteria stats without modifying anything.
    pub fn ac_stats(&self) -> AcStats {
        let range = match crate::core::ac_section_range(&self.body) {
            Some(r) => r,
            None => {
                return AcStats {
                    checked: 0,
                    unchecked: 0,
                    total: 0,
                };
            }
        };
        let section = &self.body[range];
        let unchecked = RE_UNCHECKED_AC.find_iter(section).count();
        let checked = RE_CHECKED_AC.find_iter(section).count();
        AcStats {
            checked,
            unchecked,
            total: checked + unchecked,
        }
    }

    /// Serialize preserving raw frontmatter (surgical writes).
    pub fn serialize(&self) -> String {
        let mut parts = vec!["---".to_string()];
        for (k, v) in &self.fm {
            if k.is_empty() {
                parts.push(v.clone());
            } else {
                parts.push(format!("{}:{}", k, v));
            }
        }
        parts.push("---".to_string());
        let header = parts.join("\n");
        format!("{}\n{}", header, self.body)
    }

    /// Write the ticket file back to disk (atomically, via temp + rename).
    pub fn write(&self) -> Result<()> {
        self.write_plan().execute(crate::effects::Mode::current())
    }

    pub fn write_plan(&self) -> crate::effects::FilePlan {
        crate::effects::FilePlan(vec![self.write_effect()])
    }

    pub fn write_effect(&self) -> crate::effects::FileEffect {
        crate::effects::FileEffect::ReplaceSnapshot {
            path: self.path.clone(),
            before: self.original.clone(),
            text: self.serialize(),
        }
    }
}

// --- Ticket ---

/// A parsed, validated ticket with typed fields. Constructed from a TicketFile.
/// Field access is zero-cost (&str borrows on owned Strings).
#[derive(Debug, Clone)]
pub struct Ticket {
    pub id: String,
    pub title: String,
    pub status: Status,
    pub blocked_by: Vec<String>,
    pub env: Env,
    pub priority: Option<Priority>,
    pub spec: Option<String>,
    #[allow(dead_code)] // Consumed by parent validation and CLI follow-ups.
    pub parent: Option<String>,
    pub assignee: Option<AgentId>,
    pub validation_criteria: Vec<String>,
    pub tags: Vec<String>,
    /// Machine capability requirements. Ticket only appears on frontier
    /// if the machine's capabilities are a superset of this list.
    pub requires: Vec<String>,
    pub agent_eligibility: AgentEligibility,
    pub path: PathBuf,
    pub body: String,
    /// The underlying raw file for mutations.
    pub file: TicketFile,
}

impl Ticket {
    /// Parse and validate a ticket from disk.
    pub fn parse(path: &Path) -> Result<Self> {
        let file = TicketFile::parse(path)?;
        Self::from_file(file)
    }

    /// Parse and validate from a string (for testing).
    #[allow(dead_code)]
    pub fn parse_str(content: &str, path: &Path) -> Result<Self> {
        let file = TicketFile::parse_str(content, path)?;
        Self::from_file(file)
    }

    /// Construct a validated Ticket from a TicketFile.
    fn from_file(file: TicketFile) -> Result<Self> {
        let path_display = file.path.display().to_string();

        let raw_id = file.get("id").unwrap_or("");
        let id = yaml_scalar_decode(raw_id);

        let raw_title = file.get("title").unwrap_or("");
        let title = yaml_scalar_decode(raw_title);

        let raw_status = file.get("status").unwrap_or("");
        let status =
            Status::parse(raw_status).with_context(|| format!("{}: bad status", path_display))?;

        let blocked_by = parse_blocked_by(file.get("blocked_by").unwrap_or(""));

        let raw_env = file
            .get("env")
            .map(|v| v.trim_matches('"'))
            .unwrap_or("either");
        let env = Env::parse(raw_env).with_context(|| format!("{}: bad env", path_display))?;

        let priority = match file.get("priority").map(|v| v.trim_matches('"')) {
            Some(s) => Priority::parse(s),
            None => None,
        };

        let spec = file.get("spec").map(yaml_scalar_decode);
        let parent = file.get("parent").map(yaml_scalar_decode);
        let assignee = file
            .get("assignee")
            .map(yaml_scalar_decode)
            .map(|value| {
                AgentId::parse(&value)
                    .map_err(|error| anyhow::anyhow!("{}: assignee: {}", path_display, error))
            })
            .transpose()?;

        let validation_criteria =
            parse_validation_criteria(file.get("validation_criteria").unwrap_or(""));

        let tags = parse_tags(file.get("tags").unwrap_or(""));
        let agent_eligibility = AgentEligibility::parse(file.get("agents"), &file.path)?;

        // `requires` is the canonical eligibility representation. Legacy `env`
        // contributes one capability only when no explicit requirements exist.
        let mut requires = parse_tags(file.get("requires").unwrap_or(""));
        if !requires.is_empty() && env != Env::Either {
            bail!(
                "{}: ambiguous eligibility: use either legacy env or requires, not both (set env: either or move {:?} into requires)",
                file.path.display(),
                env.as_str()
            );
        }
        if requires.is_empty() && env != Env::Either {
            requires.push(env.as_str().to_string());
        }

        Ok(Ticket {
            id,
            title,
            status,
            blocked_by,
            env,
            priority,
            spec,
            parent,
            assignee,
            validation_criteria,
            tags,
            requires,
            agent_eligibility,
            path: file.path.clone(),
            body: file.body.clone(),
            file,
        })
    }

    /// Numeric sort key: (numeric prefix, remainder).
    pub fn numeric_key(&self) -> (u64, String) {
        let re = &*RE_NUMERIC_PREFIX;
        match re.captures(&self.id) {
            Some(caps) => (caps[1].parse().unwrap_or(u64::MAX), caps[2].to_string()),
            None => (u64::MAX, self.id.clone()),
        }
    }

    /// Whether this ticket has high or urgent priority.
    pub fn is_high_priority(&self) -> bool {
        matches!(self.priority, Some(Priority::Urgent) | Some(Priority::High))
    }

    /// Sort key for priority: urgent(0) > high(1) > default/medium(2) > low(3).
    pub fn priority_sort_key(&self) -> u8 {
        self.priority.map(|p| p.sort_key()).unwrap_or(2) // None = medium/default
    }
}

// --- Corpus ---

/// Load all tickets from a .tickets/ directory.
pub fn load_corpus(dir: &Path) -> Result<Vec<Ticket>> {
    let mut tickets = Vec::new();
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "md"))
        .collect();
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        match Ticket::parse(&entry.path()) {
            Ok(ticket) => tickets.push(ticket),
            Err(e) => {
                if crate::JSON_OUTPUT.load(std::sync::atomic::Ordering::Relaxed) {
                    eprintln!(
                        "{}",
                        serde_json::json!({
                            "warning": {
                                "kind": "unparseable_ticket",
                                "path": entry.path().display().to_string(),
                                "message": e.to_string()
                            }
                        })
                    );
                } else {
                    eprintln!(
                        "{} skipping {}: {}",
                        crate::color::sym_warn(),
                        entry.file_name().to_string_lossy(),
                        e
                    );
                }
            }
        }
    }
    Ok(tickets)
}

/// Compute the frontier: open tickets with all deps done, env-filtered, priority-sorted.
pub fn frontier(corpus: &[Ticket]) -> Vec<&Ticket> {
    frontier_with_default_env(corpus, "")
}

/// Compute the frontier with a fallback default_env (from project config).
/// CREW_ENV env var takes priority over the default.
pub fn frontier_with_default_env<'a>(corpus: &'a [Ticket], default_env: &str) -> Vec<&'a Ticket> {
    let crew_env = std::env::var("CREW_ENV").unwrap_or_default();
    let effective_env = if crew_env.is_empty() {
        default_env.to_string()
    } else {
        crew_env
    };

    let capabilities = if effective_env.is_empty() {
        vec![]
    } else {
        vec![effective_env]
    };
    frontier_with_capabilities(corpus, &capabilities)
}

/// Compute the frontier from one canonical capability set.
pub fn frontier_with_capabilities<'a>(
    corpus: &'a [Ticket],
    capabilities: &[String],
) -> Vec<&'a Ticket> {
    let done: std::collections::HashSet<&str> = corpus
        .iter()
        .filter(|t| t.status == Status::Done)
        .map(|t| t.id.as_str())
        .collect();

    let parents: std::collections::HashSet<&str> = corpus
        .iter()
        .filter_map(|ticket| ticket.parent.as_deref())
        .collect();
    let mut pool: Vec<&Ticket> = corpus
        .iter()
        .filter(|t| {
            if t.status != Status::Open || parents.contains(t.id.as_str()) {
                return false;
            }
            if !t.blocked_by.iter().all(|dep| done.contains(dep.as_str())) {
                return false;
            }
            if !capabilities.is_empty() && !t.requires.iter().all(|r| capabilities.contains(r)) {
                return false;
            }
            true
        })
        .collect();

    pool.sort_by_key(|t| (t.priority_sort_key(), t.numeric_key()));
    pool
}

/// Find the maximum numeric id in a list of filenames.
pub fn max_id(names: &[String]) -> u64 {
    names
        .iter()
        .filter_map(|n| {
            RE_FILENAME_ID
                .captures(n)
                .map(|c| c[1].parse::<u64>().unwrap_or(0))
        })
        .max()
        .unwrap_or(0)
}

/// Determine the id zero-padding width from existing filenames.
pub fn id_width(names: &[String]) -> usize {
    names
        .iter()
        .filter_map(|n| RE_FILENAME_ID.captures(n).map(|c| c[1].len()))
        .max()
        .unwrap_or(2)
}

/// Write each blocker as its ticket's own ID, so `1` stored for `01` cannot dangle.
/// An ID with no ticket stays as typed: validate reports it.
pub fn resolve_blockers<S: AsRef<str>>(corpus: &[Ticket], ids: &[S]) -> Result<Vec<String>> {
    ids.iter()
        .map(|id| match find_ticket(corpus, id.as_ref()) {
            Ok(ticket) => Ok(ticket.id.clone()),
            Err(error)
                if error
                    .downcast_ref::<crate::DomainError>()
                    .is_some_and(|e| e.kind == crate::ErrorKind::NotFound) =>
            {
                Ok(id.as_ref().to_owned())
            }
            Err(error) => Err(error),
        })
        .collect()
}

/// Find a ticket by ID. A number finds its ticket without the leading zeros
/// (`1` for `01`) when no ID matches exactly. More than one match is refused:
/// taking the first would silently target the wrong ticket.
pub fn find_ticket<'a>(corpus: &'a [Ticket], id: &str) -> Result<&'a Ticket> {
    let mut matches: Vec<&Ticket> = corpus.iter().filter(|ticket| ticket.id == id).collect();
    if matches.is_empty() && !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
        let number = id.trim_start_matches('0');
        matches = corpus
            .iter()
            .filter(|ticket| ticket.id.trim_start_matches('0') == number)
            .collect();
    }
    match matches.as_slice() {
        [] => Err(crate::DomainError::new(
            crate::ErrorKind::NotFound,
            format!("no ticket with id {id:?}"),
        )
        .into()),
        [only] => Ok(only),
        _ => {
            let mut names: Vec<String> = matches
                .iter()
                .map(|ticket| {
                    ticket
                        .path
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .to_string()
                })
                .collect();
            names.sort();
            let hint = if matches.iter().all(|ticket| ticket.id == matches[0].id) {
                "resolve the collision first: `tkt validate` reports duplicate ids; `tkt rebase` renumbers local tickets that collide with upstream"
            } else {
                "give the id in full, with its leading zeros"
            };
            Err(crate::DomainError::with_hint(
                crate::ErrorKind::Conflict,
                format!(
                    "id {:?} is ambiguous: {} tickets share it ({})",
                    id,
                    names.len(),
                    names.join(", ")
                ),
                hint.to_string(),
            )
            .into())
        }
    }
}

/// [`find_ticket`] for a `--parent` value, returning the parent's full ID.
pub fn find_parent<'a>(corpus: &'a [Ticket], id: &str) -> Result<&'a str> {
    match find_ticket(corpus, id) {
        Ok(parent) => Ok(&parent.id),
        Err(error) => match error.downcast_ref::<crate::DomainError>() {
            Some(cause) if cause.kind == crate::ErrorKind::NotFound => {
                Err(crate::DomainError::new(
                    crate::ErrorKind::NotFound,
                    format!("parent ticket {id} not found"),
                )
                .into())
            }
            _ => Err(error),
        },
    }
}

/// Corpus index for resolving `blocked_by` references.
///
/// `ids` is the set of canonical ticket ids (filename numeric prefixes).
/// `slug_to_id` maps a full filename stem (`004-spike-foo`) to its id (`004`),
/// with slug collisions removed (an id whose stem is shared is left out to keep
/// resolution unambiguous). `width` is the corpus zero-padding width.
pub struct CorpusIndex {
    pub ids: std::collections::HashSet<String>,
    pub slug_to_id: std::collections::HashMap<String, String>,
    pub width: usize,
}

/// Build a [`CorpusIndex`] from a list of `.md` ticket filenames.
///
/// Filenames are expected as `NNN-slug.md`; the numeric prefix is the id and the
/// full stem `NNN-slug` maps back to it. Non-numeric filenames are ignored (their
/// ids come from other schemes handled elsewhere — see #164).
pub fn corpus_index(names: &[String]) -> CorpusIndex {
    let mut ids = std::collections::HashSet::new();
    // Detect stem collisions: a stem seen twice must not resolve (ambiguous).
    let mut stem_counts: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    let mut slug_to_id: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();

    for name in names {
        let stem = name.strip_suffix(".md").unwrap_or(name);
        if let Some(caps) = RE_FILENAME_ID.captures(name) {
            let id = caps[1].to_string();
            ids.insert(id.clone());
            *stem_counts.entry(stem.to_string()).or_insert(0) += 1;
            slug_to_id.insert(stem.to_string(), id);
        }
    }
    // Drop any stem that appeared more than once — ambiguous, do not resolve.
    slug_to_id.retain(|stem, _| stem_counts.get(stem).copied().unwrap_or(0) == 1);

    CorpusIndex {
        ids,
        slug_to_id,
        width: id_width(names),
    }
}

/// Resolve a single `blocked_by` reference to its canonical padded id.
///
/// Accepts: already-canonical ids (`"01"`), underpadded/bare numbers (`"1"`),
/// and numeric-prefixed slug refs (`"004-spike-foo"`). Returns the canonical id
/// **only when it resolves to exactly one existing ticket** (unique-match guard).
///
/// Returns `None` when the ref is already canonical (no change needed), or when
/// it cannot be resolved to exactly one existing id — genuinely dangling and
/// ambiguous refs are left untouched so `validate` still reports them.
pub fn resolve_blocked_by_ref(raw: &str, index: &CorpusIndex) -> Option<String> {
    let cleaned = raw.trim().trim_matches('"').trim_matches('\'').trim();
    if cleaned.is_empty() {
        return None;
    }

    // Already a known canonical id — no change.
    if index.ids.contains(cleaned) {
        return None;
    }

    // Numeric-prefixed slug ref: "004-spike-foo" -> stem match -> id.
    // Only when the whole stem uniquely maps to an id.
    if let Some(id) = index.slug_to_id.get(cleaned) {
        if id != cleaned {
            return Some(id.clone());
        }
        return None;
    }

    // Numeric (bare/underpadded): "5" -> pad to width -> "05", if that id exists.
    if let Some(caps) = RE_NUMERIC_PREFIX.captures(cleaned) {
        // Only a pure number (no slug suffix) is safe to re-pad by value.
        let (digits, rest) = (&caps[1], &caps[2]);
        if rest.is_empty() {
            if let Ok(n) = digits.parse::<u64>() {
                let padded = format!("{:0>width$}", n, width = index.width);
                if padded != cleaned && index.ids.contains(&padded) {
                    return Some(padded);
                }
                // Also try matching any known id by numeric value (mixed-width corpus).
                let unique: Vec<&String> = index
                    .ids
                    .iter()
                    .filter(|id| id.parse::<u64>().ok() == Some(n))
                    .collect();
                if unique.len() == 1 && *unique[0] != cleaned {
                    return Some(unique[0].clone());
                }
            }
        }
    }

    None
}

// --- Helpers ---

fn is_fence(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed == "---"
}

/// Parse a blocked_by field value into a Vec of IDs.
/// Supports inline array `["01", "03"]`, block-style YAML list, and bare scalars.
fn parse_blocked_by(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    // Inline array format: ["01", "03"]
    if trimmed.starts_with('[') && trimmed.ends_with(']') {
        let inner = &trimmed[1..trimmed.len() - 1];
        return inner
            .split(',')
            .map(yaml_scalar_decode)
            .filter(|s| !s.is_empty())
            .collect();
    }
    // Multi-line YAML list format:
    //   - "01"
    //   - "03"
    if raw.contains('\n') || trimmed.starts_with('-') {
        return raw
            .split('\n')
            .map(|line| line.trim())
            .filter(|line| line.starts_with('-'))
            .map(|line| {
                let val = line[1..].trim();
                yaml_scalar_decode(val)
            })
            .filter(|s| !s.is_empty())
            .collect();
    }
    // Bare scalar: "01, 04" or "01"
    trimmed
        .split(',')
        .map(|s| s.trim().trim_matches('"').trim_matches('\'').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Parse validation_criteria from frontmatter.
/// Supports both inline array `["a", "b"]` and multi-line YAML list:
/// ```yaml
/// validation_criteria:
///   - "cargo test passes"
///   - "login returns JWT"
/// ```
pub(super) fn parse_validation_criteria(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    // Inline array format: ["a", "b"]
    if trimmed.starts_with('[') && trimmed.ends_with(']') {
        let inner = &trimmed[1..trimmed.len() - 1];
        return inner
            .split(',')
            .map(yaml_scalar_decode)
            .filter(|s| !s.is_empty())
            .collect();
    }
    // Multi-line YAML list format (continuation lines joined with newlines):
    //   - "criterion one"
    //   - "criterion two"
    raw.split('\n')
        .map(|line| line.trim())
        .filter(|line| line.starts_with('-'))
        .map(|line| {
            let val = line[1..].trim();
            yaml_scalar_decode(val)
        })
        .filter(|s| !s.is_empty())
        .collect()
}

/// Parse tags from frontmatter. Same format as validation_criteria.
fn parse_tags(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.starts_with('[') && trimmed.ends_with(']') {
        let inner = &trimmed[1..trimmed.len() - 1];
        return inner
            .split(',')
            .map(|s| s.trim().trim_matches('"').trim_matches('\'').to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
    raw.split('\n')
        .map(|line| line.trim())
        .filter(|line| line.starts_with('-'))
        .map(|line| {
            line[1..]
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

// --- YAML/JSON escaping ---

/// Escape a string for use inside YAML double-quoted scalars.
pub fn yaml_scalar_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c if c.is_control() => {
                out.push_str(&format!("\\x{:02X}", c as u32));
            }
            _ => out.push(c),
        }
    }
    out
}

/// Decode YAML double-quoted scalar escapes when reading values.
pub fn yaml_scalar_unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('0') => out.push('\0'),
                Some('x') => {
                    let hex: String = chars.by_ref().take(2).collect();
                    if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                        out.push(byte as char);
                    } else {
                        out.push_str("\\x");
                        out.push_str(&hex);
                    }
                }
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Decode a scalar according to the narrow frontmatter contract.
///
/// Plain scalars are user-owned text, so their bytes must not be interpreted as YAML
/// escapes. Only a complete double-quoted scalar uses the escape decoder; single-quoted
/// values are accepted as literal text for backwards-compatible hand editing.
fn yaml_scalar_decode(raw: &str) -> String {
    let trimmed = raw.trim();
    match trimmed
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
    {
        Some(value) => yaml_scalar_unescape(value),
        None => trimmed
            .strip_prefix('\'')
            .and_then(|value| value.strip_suffix('\''))
            .unwrap_or(trimmed)
            .to_string(),
    }
}

/// Escape a string for use inside a JSON string value (between quotes).
pub fn json_string_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                out.push_str(&format!("\\u{:04X}", c as u32));
            }
            _ => out.push(c),
        }
    }
    out
}

pub const DEFAULT_INTENT_PROMPT: &str =
    "Describe the change, why it is needed, and link its source (--spec or a #NN reference).";
pub const DEFAULT_AC_PROMPT: &str = "Define an observable result and how to verify it.";

/// Parameters for creating a new ticket file.
pub struct NewTicketParams<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub body: Option<&'a str>,
    pub blocked_by: &'a [String],
    pub env: Option<&'a str>,
    pub spec: Option<&'a str>,
    pub priority: Option<&'a str>,
    pub status: Option<&'a str>,
    pub validation_criteria: &'a [String],
    pub tags: &'a [String],
    pub requires: &'a [String],
    pub agent_eligibility: &'a AgentEligibility,
}

/// Generate the text for a new ticket file.
pub fn new_ticket_text(p: &NewTicketParams) -> String {
    let status_val = p.status.unwrap_or("open");
    let mut fm_lines = vec![
        format!("id: \"{}\"", yaml_scalar_escape(p.id)),
        format!("title: \"{}\"", yaml_scalar_escape(p.title)),
        format!("status: {}", status_val),
    ];
    let deps = p
        .blocked_by
        .iter()
        .map(|d| format!("\"{}\"", yaml_scalar_escape(d)))
        .collect::<Vec<_>>()
        .join(", ");
    fm_lines.push(format!("blocked_by: [{}]", deps));
    if let Some(e) = p.env {
        fm_lines.push(format!("env: {}", e));
    }
    if let Some(s) = p.spec {
        fm_lines.push(format!("spec: \"{}\"", yaml_scalar_escape(s)));
    }
    if let Some(prio) = p.priority {
        fm_lines.push(format!("priority: {}", prio));
    }
    if !p.validation_criteria.is_empty() {
        fm_lines.push("validation_criteria:".to_string());
        for vc in p.validation_criteria {
            fm_lines.push(format!("  - \"{}\"", yaml_scalar_escape(vc)));
        }
    }
    if !p.tags.is_empty() {
        let tags_str = p
            .tags
            .iter()
            .map(|t| format!("\"{}\"", yaml_scalar_escape(t)))
            .collect::<Vec<_>>()
            .join(", ");
        fm_lines.push(format!("tags: [{}]", tags_str));
    }
    if !p.requires.is_empty() {
        let req_str = p
            .requires
            .iter()
            .map(|r| format!("\"{}\"", yaml_scalar_escape(r)))
            .collect::<Vec<_>>()
            .join(", ");
        fm_lines.push(format!("requires: [{}]", req_str));
    }
    let agents = p.agent_eligibility.signed_values();
    if !agents.is_empty() {
        let value = agents
            .iter()
            .map(|agent| format!("\"{}\"", yaml_scalar_escape(agent)))
            .collect::<Vec<_>>()
            .join(", ");
        fm_lines.push(format!("agents: [{}]", value));
    }
    let body = p.body.map(str::to_string).unwrap_or_else(|| {
        format!(
            "\n# {}\n\n## What to build\n\n{}\n\n## Acceptance criteria\n\n- [ ] {}\n",
            p.title, DEFAULT_INTENT_PROMPT, DEFAULT_AC_PROMPT
        )
    });
    format!("---\n{}\n---\n{}", fm_lines.join("\n"), body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn idx(names: &[&str]) -> CorpusIndex {
        corpus_index(&names.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn resolve_pads_underpadded_numeric() {
        let i = idx(&["01-a.md", "05-b.md"]);
        assert_eq!(resolve_blocked_by_ref("5", &i).as_deref(), Some("05"));
        assert_eq!(resolve_blocked_by_ref("\"5\"", &i).as_deref(), Some("05"));
    }

    #[test]
    fn resolve_strips_numeric_prefixed_slug() {
        let i = idx(&["004-spike-foo.md", "007-bar.md"]);
        assert_eq!(
            resolve_blocked_by_ref("004-spike-foo", &i).as_deref(),
            Some("004")
        );
    }

    #[test]
    fn resolve_noop_on_canonical() {
        let i = idx(&["01-a.md", "05-b.md"]);
        assert_eq!(resolve_blocked_by_ref("05", &i), None);
    }

    #[test]
    fn resolve_leaves_dangling_untouched() {
        // "99" pads to itself and no ticket exists -> unresolvable, leave it.
        let i = idx(&["01-a.md", "05-b.md"]);
        assert_eq!(resolve_blocked_by_ref("99", &i), None);
        assert_eq!(resolve_blocked_by_ref("7", &i), None);
    }

    #[test]
    fn resolve_width_three_corpus() {
        let i = idx(&["001-a.md", "010-b.md"]);
        assert_eq!(resolve_blocked_by_ref("1", &i).as_deref(), Some("001"));
        assert_eq!(resolve_blocked_by_ref("10", &i).as_deref(), Some("010"));
    }

    #[test]
    fn resolve_slug_collision_is_ambiguous_noop() {
        // Two files sharing the same stem must not resolve.
        let i = idx(&["01-dup.md", "01-dup.md"]);
        // stem "01-dup" appeared twice -> dropped from slug_to_id; but "01" id still known,
        // so a bare "01" is canonical (None), and the slug stem does not resolve.
        assert_eq!(resolve_blocked_by_ref("01-dup", &i), None);
    }

    #[test]
    fn resolve_empty_is_noop() {
        let i = idx(&["01-a.md"]);
        assert_eq!(resolve_blocked_by_ref("", &i), None);
        assert_eq!(resolve_blocked_by_ref("  ", &i), None);
    }

    #[test]
    fn resolve_idempotent() {
        let i = idx(&["01-a.md", "05-b.md"]);
        let once = resolve_blocked_by_ref("5", &i).unwrap();
        // Resolving the resolved value is a no-op (already canonical).
        assert_eq!(resolve_blocked_by_ref(&once, &i), None);
    }

    #[test]
    fn parse_basic_ticket() {
        let mut f = NamedTempFile::new().unwrap();
        write!(f, "---\nid: \"01\"\ntitle: \"Test ticket\"\nstatus: open\nblocked_by: []\n---\n\n# Test\n\n- [ ] AC1\n").unwrap();
        let t = Ticket::parse(f.path()).unwrap();
        assert_eq!(t.id, "01");
        assert_eq!(t.title, "Test ticket");
        assert_eq!(t.status, Status::Open);
        assert!(t.blocked_by.is_empty());
    }

    #[test]
    fn parse_rejects_duplicate_frontmatter_keys_with_line_context() {
        for (name, field) in [
            ("status", "status: open\nstatus: done"),
            ("id", "id: \"01\"\nid: \"99\"\nstatus: open"),
            (
                "blocked_by",
                "status: open\nblocked_by:\n  - \"01\"\nblocked_by: [\"02\"]",
            ),
        ] {
            let content = format!(
                "---\nid: \"01\"\ntitle: \"Duplicate {name}\"\n{field}\nblocked_by: []\n---\n\n# Test\n"
            );
            let err = Ticket::parse_str(&content, Path::new("duplicate.md"))
                .unwrap_err()
                .to_string();
            assert!(err.contains("duplicate frontmatter key"), "{err}");
            assert!(err.contains(name), "{err}");
            assert!(err.contains("line"), "{err}");
        }
    }

    #[test]
    fn parse_rejects_mixed_legacy_env_and_requires() {
        let content = "---\nid: \"01\"\ntitle: \"Mixed\"\nstatus: open\nblocked_by: []\nenv: corp\nrequires: [gpu]\n---\n\n# Test\n";
        let err = Ticket::parse_str(content, Path::new("mixed.md"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("ambiguous eligibility"), "{err}");
        assert!(err.contains("env") && err.contains("requires"), "{err}");
    }

    #[test]
    fn parse_ticket_with_deps() {
        let mut f = NamedTempFile::new().unwrap();
        write!(f, "---\nid: \"05\"\ntitle: \"Depends on others\"\nstatus: open\nblocked_by: [\"01\", \"03\"]\npriority: high\nenv: corp\nspec: \"my-spec\"\n---\n\n# Body\n").unwrap();
        let t = Ticket::parse(f.path()).unwrap();
        assert_eq!(t.blocked_by, vec!["01", "03"]);
        assert!(t.is_high_priority());
        assert_eq!(t.env, Env::Corp);
        assert_eq!(t.spec.as_deref(), Some("my-spec"));
    }

    #[test]
    fn parse_unquoted_scalars_preserve_backslashes() {
        let content = r#"---
id: 05
title: C:\notes
status: open
blocked_by: []
spec: regex \d+
---

# Body
"#;
        let t = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        assert_eq!(t.title, r"C:\notes");
        assert_eq!(t.spec.as_deref(), Some(r"regex \d+"));
    }

    #[test]
    fn parse_double_quoted_scalars_decode_escapes() {
        let content = "---\nid: \"05\"\ntitle: \"Line\\nbreak\"\nstatus: open\nblocked_by: []\nspec: \"C:\\\\notes\"\n---\n\n# Body\n";
        let t = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        assert_eq!(t.title, "Line\nbreak");
        assert_eq!(t.spec.as_deref(), Some(r"C:\notes"));
    }

    #[test]
    fn parse_blocked_by_block_style() {
        let content = "---\nid: \"05\"\ntitle: \"Block deps\"\nstatus: open\nblocked_by:\n  - \"01\"\n  - \"03\"\n---\n\n# Body\n";
        let t = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        assert_eq!(t.blocked_by, vec!["01", "03"]);
    }

    #[test]
    fn parse_single_item_block_style_blocked_by() {
        let content =
            "---\nid: \"05\"\ntitle: \"One dependency\"\nstatus: open\nblocked_by:\n  - \"01\"\n---\n\n# Body\n";
        let t = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        assert_eq!(t.blocked_by, vec!["01"]);
    }

    #[test]
    fn parse_blocked_by_bare_scalar() {
        let content =
            "---\nid: \"05\"\ntitle: \"Bare\"\nstatus: open\nblocked_by: 01, 04\n---\n\n# Body\n";
        let t = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        assert_eq!(t.blocked_by, vec!["01", "04"]);
    }

    #[test]
    fn parse_blocked_by_single_bare() {
        let content =
            "---\nid: \"05\"\ntitle: \"Bare\"\nstatus: open\nblocked_by: 01\n---\n\n# Body\n";
        let t = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        assert_eq!(t.blocked_by, vec!["01"]);
    }

    #[test]
    fn parse_tolerates_utf8_bom() {
        let content = "\u{FEFF}---\nid: \"05\"\ntitle: \"BOM\"\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        let t = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        assert_eq!(t.id, "05");
        assert_eq!(t.title, "BOM");
    }

    #[test]
    fn parse_tolerates_comment_lines() {
        let content = "---\n# this is a note\nid: \"05\"\ntitle: \"Commented\"\n  # indented note\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        let t = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        assert_eq!(t.id, "05");
        assert_eq!(t.title, "Commented");
        assert_eq!(t.status, Status::Open);
    }

    #[test]
    fn parse_indented_comments_inside_block_style_dependencies() {
        let content = "---\nid: \"05\"\ntitle: \"Commented\"\nstatus: open\nblocked_by:\n  - \"01\"\n  # hand note\n  - \"03\"\n---\n\n# Body\n";
        let ticket = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        assert_eq!(ticket.blocked_by, vec!["01", "03"]);
    }

    #[test]
    fn parse_serialize_roundtrip_preserves_indented_comment_without_corrupting_value() {
        let content = "---\nid: \"05\"\ntitle: \"Commented\"\n  # hand note\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        let file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        let serialized = file.serialize();
        assert!(serialized.contains("  # hand note"));
        let reparsed = Ticket::parse_str(&serialized, Path::new("t.md")).unwrap();
        assert_eq!(reparsed.title, "Commented");
    }

    #[test]
    fn parse_tolerates_space_before_colon() {
        let content =
            "---\nid : \"05\"\ntitle : \"Spaced\"\nstatus : open\nblocked_by : []\n---\n\n# Body\n";
        let t = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        assert_eq!(t.id, "05");
        assert_eq!(t.title, "Spaced");
        assert_eq!(t.status, Status::Open);
    }

    #[test]
    fn parse_still_bails_on_missing_opening_fence() {
        let content = "id: \"05\"\ntitle: \"No fence\"\nstatus: open\nblocked_by: []\n";
        assert!(Ticket::parse_str(content, Path::new("t.md")).is_err());
    }

    #[test]
    fn parse_still_bails_on_missing_closing_fence() {
        let content = "---\nid: \"05\"\ntitle: \"No close\"\nstatus: open\nblocked_by: []\n\n# Body never closed\n";
        assert!(Ticket::parse_str(content, Path::new("t.md")).is_err());
    }

    #[test]
    fn parse_still_bails_on_garbage_line() {
        let content = "---\nid: \"05\"\ntitle: \"Garbage\"\nthis is not valid frontmatter\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        assert!(Ticket::parse_str(content, Path::new("t.md")).is_err());
    }

    #[test]
    fn frontier_filters_correctly() {
        let content_done = "---\nid: \"01\"\ntitle: \"Done\"\nstatus: done\nblocked_by: []\n---\n";
        let content_open =
            "---\nid: \"02\"\ntitle: \"Open\"\nstatus: open\nblocked_by: [\"01\"]\n---\n";
        let content_blocked =
            "---\nid: \"03\"\ntitle: \"Blocked\"\nstatus: open\nblocked_by: [\"99\"]\n---\n";

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("01-done.md"), content_done).unwrap();
        std::fs::write(dir.path().join("02-open.md"), content_open).unwrap();
        std::fs::write(dir.path().join("03-blocked.md"), content_blocked).unwrap();

        let corpus = load_corpus(dir.path()).unwrap();
        let front = frontier(&corpus);
        assert_eq!(front.len(), 1);
        assert_eq!(front[0].id, "02");
    }

    #[test]
    fn frontier_excludes_backlog() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("01-open.md"),
            "---\nid: \"01\"\ntitle: \"Open\"\nstatus: open\nblocked_by: []\n---\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("02-backlog.md"),
            "---\nid: \"02\"\ntitle: \"Backlog\"\nstatus: backlog\nblocked_by: []\n---\n",
        )
        .unwrap();

        let corpus = load_corpus(dir.path()).unwrap();
        let front = frontier(&corpus);
        assert_eq!(front.len(), 1);
        assert_eq!(front[0].id, "01");
    }

    #[test]
    fn frontier_sorts_by_priority_buckets() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("01-low.md"),
            "---\nid: \"01\"\ntitle: \"Low\"\nstatus: open\nblocked_by: []\npriority: low\n---\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("02-none.md"),
            "---\nid: \"02\"\ntitle: \"Default\"\nstatus: open\nblocked_by: []\n---\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("03-urgent.md"),
            "---\nid: \"03\"\ntitle: \"Urgent\"\nstatus: open\nblocked_by: []\npriority: urgent\n---\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("04-high.md"),
            "---\nid: \"04\"\ntitle: \"High\"\nstatus: open\nblocked_by: []\npriority: high\n---\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("05-medium.md"),
            "---\nid: \"05\"\ntitle: \"Medium\"\nstatus: open\nblocked_by: []\npriority: medium\n---\n",
        )
        .unwrap();

        let corpus = load_corpus(dir.path()).unwrap();
        let front = frontier(&corpus);
        let ids: Vec<&str> = front.iter().map(|t| t.id.as_str()).collect();
        // urgent(03) → high(04) → default/medium(02,05) → low(01)
        assert_eq!(ids, vec!["03", "04", "02", "05", "01"]);
    }

    #[test]
    fn surgical_edit_preserves_unknown_fields() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\ncustom_field: hello\n---\n\n# Body\n";
        let mut t = Ticket::parse_str(content, Path::new("test.md")).unwrap();
        t.file.set_field("status", "done");
        let out = t.file.serialize();
        assert!(out.contains("status: done"));
        assert!(out.contains("custom_field: hello"));
    }

    #[test]
    fn yaml_escape_handles_special_chars() {
        assert_eq!(yaml_scalar_escape("hello"), "hello");
        assert_eq!(yaml_scalar_escape(""), "");
        assert_eq!(yaml_scalar_escape(r#"Fix "ready""#), r#"Fix \"ready\""#);
        assert_eq!(yaml_scalar_escape("back\\slash"), "back\\\\slash");
        assert_eq!(yaml_scalar_escape("line\nbreak"), "line\\nbreak");
        assert_eq!(yaml_scalar_escape("tab\there"), "tab\\there");
        assert_eq!(yaml_scalar_escape("cr\rhere"), "cr\\rhere");
        assert_eq!(yaml_scalar_escape("null\0byte"), "null\\0byte");
        assert_eq!(yaml_scalar_escape("unicode: café"), "unicode: café");
        assert_eq!(yaml_scalar_escape("a\"b\\c\nd"), "a\\\"b\\\\c\\nd");
    }

    #[test]
    fn json_escape_handles_special_chars() {
        assert_eq!(json_string_escape("hello"), "hello");
        assert_eq!(json_string_escape(""), "");
        assert_eq!(json_string_escape(r#"has "quotes""#), r#"has \"quotes\""#);
        assert_eq!(json_string_escape("back\\slash"), "back\\\\slash");
        assert_eq!(json_string_escape("line\nbreak"), "line\\nbreak");
        assert_eq!(json_string_escape("tab\there"), "tab\\there");
        assert_eq!(json_string_escape("cr\rhere"), "cr\\rhere");
        assert_eq!(json_string_escape("unicode: café"), "unicode: café");
        let with_ctrl = format!("ctrl{}here", '\x01');
        assert_eq!(json_string_escape(&with_ctrl), "ctrl\\u0001here");
        assert_eq!(json_string_escape("a\"b\\c\nd"), "a\\\"b\\\\c\\nd");
    }

    #[test]
    fn new_ticket_text_escapes_title() {
        let text = new_ticket_text(&NewTicketParams {
            id: "01",
            title: "Fix \"ready\" command",
            body: None,
            blocked_by: &[],
            env: None,
            spec: None,
            priority: None,
            status: None,
            validation_criteria: &[],
            tags: &[],
            requires: &[],
            agent_eligibility: &AgentEligibility::Any,
        });
        assert!(text.contains(r#"title: "Fix \"ready\" command""#));
        let t = Ticket::parse_str(&text, Path::new("test.md")).unwrap();
        assert!(t.title.contains("ready"));
    }

    #[test]
    fn status_enum_parse() {
        assert_eq!(Status::parse("open").unwrap(), Status::Open);
        assert_eq!(Status::parse("in_progress").unwrap(), Status::InProgress);
        assert_eq!(Status::parse("done").unwrap(), Status::Done);
        assert!(Status::parse("invalid").is_err());
    }

    #[test]
    fn env_enum_parse() {
        assert_eq!(Env::parse("corp").unwrap(), Env::Corp);
        assert_eq!(Env::parse("personal").unwrap(), Env::Personal);
        assert_eq!(Env::parse("either").unwrap(), Env::Either);
        assert!(Env::parse("invalid").is_err());
    }

    #[test]
    fn invalid_status_rejected_at_parse() {
        let content =
            "---\nid: \"01\"\ntitle: \"Bad\"\nstatus: invalid\nblocked_by: []\n---\n\n# Bad\n";
        let result = Ticket::parse_str(content, Path::new("test.md"));
        assert!(result.is_err());
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("status") || msg.contains("invalid"));
    }

    #[test]
    fn invalid_env_rejected_at_parse() {
        let content = "---\nid: \"01\"\ntitle: \"Bad\"\nstatus: open\nblocked_by: []\nenv: bogus\n---\n\n# Bad\n";
        let result = Ticket::parse_str(content, Path::new("test.md"));
        assert!(result.is_err());
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("env") || msg.contains("bogus"));
    }

    // --- Typed mutation method tests ---

    #[test]
    fn set_status_typed() {
        let content =
            "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        file.set_status(Status::Done);
        let out = file.serialize();
        assert!(out.contains("status: done"));
        assert!(!out.contains("status: open"));
    }

    #[test]
    fn set_status_preserves_other_fields() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: [\"02\"]\npriority: high\n---\n\n# Body\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        file.set_status(Status::InProgress);
        let out = file.serialize();
        assert!(out.contains("status: in_progress"));
        assert!(out.contains("priority: high"));
        assert!(out.contains("blocked_by: [\"02\"]"));
    }

    #[test]
    fn set_blocked_by_empty() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: [\"02\", \"03\"]\n---\n\n# Body\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        let empty: Vec<&str> = vec![];
        file.set_blocked_by(&empty);
        let out = file.serialize();
        assert!(out.contains("blocked_by: []"));
    }

    #[test]
    fn set_blocked_by_multiple() {
        let content =
            "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        file.set_blocked_by(&["05", "10"]);
        let out = file.serialize();
        assert!(out.contains("blocked_by: [\"05\", \"10\"]"));
    }

    #[test]
    fn set_blocked_by_escapes_values() {
        let content =
            "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        file.set_blocked_by(&["01"]);
        let out = file.serialize();
        assert!(out.contains("blocked_by: [\"01\"]"));
    }

    #[test]
    fn parse_parent_decodes_yaml_scalar() {
        let content = r#"---
id: "01"
title: "Test"
status: open
blocked_by: []
parent: "epic\"01"
---

# Body
"#;
        let ticket = Ticket::parse_str(content, Path::new("t.md")).unwrap();

        assert_eq!(ticket.parent.as_deref(), Some("epic\"01"));
    }

    #[test]
    fn parse_without_parent_remains_parentless() {
        let content =
            "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        let ticket = Ticket::parse_str(content, Path::new("t.md")).unwrap();

        assert_eq!(ticket.parent, None);
        assert!(!ticket.file.serialize().contains("parent:"));
    }

    #[test]
    fn set_parent_replaces_in_place_and_preserves_other_content() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\ncustom: keep:raw\nparent: \"epic-01\"\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();

        file.set_parent("epic\"02");

        assert_eq!(
            file.serialize(),
            "---\nid: \"01\"\ntitle: \"Test\"\ncustom: keep:raw\nparent: \"epic\\\"02\"\nstatus: open\nblocked_by: []\n---\n\n# Body\n"
        );
    }

    #[test]
    fn set_parent_appends_when_absent() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\ncustom: unchanged\n---\n\n# Body\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();

        file.set_parent("epic-01");

        assert_eq!(
            file.serialize(),
            "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\ncustom: unchanged\nparent: \"epic-01\"\n---\n\n# Body\n"
        );
    }

    #[test]
    fn remove_parent_preserves_other_content() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\ncustom: unchanged\nparent: \"epic-01\"\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();

        file.remove_parent();

        assert_eq!(
            file.serialize(),
            "---\nid: \"01\"\ntitle: \"Test\"\ncustom: unchanged\nstatus: open\nblocked_by: []\n---\n\n# Body\n"
        );
    }

    #[test]
    fn remove_parent_is_noop_when_absent() {
        let content =
            "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();

        file.remove_parent();

        assert_eq!(file.serialize(), content);
    }

    #[test]
    fn parent_round_trip_preserves_value_and_raw_content() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nparent: \"epic-01\"\ncustom: unchanged\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        let ticket = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        let serialized = ticket.file.serialize();

        let reparsed = Ticket::parse_str(&serialized, Path::new("t.md")).unwrap();

        assert_eq!(reparsed.parent, ticket.parent);
        assert_eq!(reparsed.file.get("custom"), Some("unchanged"));
        assert_eq!(reparsed.body, ticket.body);
        assert_eq!(serialized, content);
    }

    #[test]
    fn set_priority_some() {
        let content =
            "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        file.set_priority(Some(Priority::Urgent));
        let out = file.serialize();
        assert!(out.contains("priority: urgent"));
    }

    #[test]
    fn set_priority_none_removes_field() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\npriority: high\n---\n\n# Body\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        file.set_priority(None);
        let out = file.serialize();
        assert!(!out.contains("priority"));
    }

    #[test]
    fn set_env_some() {
        let content =
            "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Body\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        file.set_env(Some(Env::Corp));
        let out = file.serialize();
        assert!(out.contains("env: corp"));
    }

    #[test]
    fn set_env_none_removes_field() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\nenv: personal\n---\n\n# Body\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        file.set_env(None);
        let out = file.serialize();
        assert!(!out.contains("env"));
    }

    #[test]
    fn append_resolution_basic() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Test\n\n## Acceptance criteria\n\n- [x] Done\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        file.append_resolution("2026-08-10", "Shipped it", None);
        assert!(file.body.contains("## Resolution (2026-08-10)"));
        assert!(file.body.contains("Shipped it"));
        assert!(!file.body.contains("Spike branch"));
    }

    #[test]
    fn append_resolution_with_spike() {
        let content =
            "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Test\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        file.append_resolution("2026-08-10", "Validated", Some("spike/experiment"));
        assert!(file.body.contains("## Resolution (2026-08-10)"));
        assert!(file.body.contains("Validated"));
        assert!(file.body.contains("Spike branch: spike/experiment"));
    }

    #[test]
    fn append_resolution_idempotent() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Test\n\n## Resolution (2026-01-01)\n\nAlready here\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        let before = file.body.clone();
        file.append_resolution("2026-08-10", "New note", None);
        assert_eq!(file.body, before);
    }

    #[test]
    fn check_acs_all() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Test\n\n## Acceptance criteria\n\n- [ ] First\n- [ ] Second\n- [x] Already done\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        let stats = file.check_acs(AcSelection::All);
        assert_eq!(stats.total, 3);
        assert_eq!(stats.checked, 3);
        assert_eq!(stats.unchecked, 0);
        assert!(!file.body.contains("- [ ]"));
    }

    #[test]
    fn check_acs_indices() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Test\n\n## Acceptance criteria\n\n- [ ] First\n- [ ] Second\n- [ ] Third\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        let stats = file.check_acs(AcSelection::Indices(&[1, 3]));
        assert_eq!(stats.total, 3);
        assert_eq!(stats.checked, 2);
        assert_eq!(stats.unchecked, 1);
        // Second item should still be unchecked
        assert!(file.body.contains("- [x] First"));
        assert!(file.body.contains("- [ ] Second"));
        assert!(file.body.contains("- [x] Third"));
    }

    #[test]
    fn check_acs_no_section() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Test\n\nNo AC section here.\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        let stats = file.check_acs(AcSelection::All);
        assert_eq!(stats.total, 0);
    }

    #[test]
    fn ac_stats_without_mutation() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Test\n\n## Acceptance criteria\n\n- [x] Done\n- [ ] Not done\n- [ ] Also not\n";
        let file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        let stats = file.ac_stats();
        assert_eq!(stats.total, 3);
        assert_eq!(stats.checked, 1);
        assert_eq!(stats.unchecked, 2);
    }

    #[test]
    fn ac_stats_counts_uppercase_x_as_checked() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Test\n\n## Acceptance criteria\n\n- [X] Done\n";
        let file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        assert_eq!(
            file.ac_stats(),
            AcStats {
                checked: 1,
                unchecked: 0,
                total: 1
            }
        );
    }

    #[test]
    fn parse_validation_criteria_multiline() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\nvalidation_criteria:\n  - \"cargo test passes\"\n  - \"clippy zero warnings\"\n  - \"integration test covers flow\"\n---\n\n# Test\n";
        let ticket = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        assert_eq!(ticket.validation_criteria.len(), 3);
        assert_eq!(ticket.validation_criteria[0], "cargo test passes");
        assert_eq!(ticket.validation_criteria[1], "clippy zero warnings");
        assert_eq!(
            ticket.validation_criteria[2],
            "integration test covers flow"
        );
    }

    #[test]
    fn parse_validation_criteria_inline_array() {
        let content = "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\nvalidation_criteria: [\"test passes\", \"lint clean\"]\n---\n\n# Test\n";
        let ticket = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        assert_eq!(ticket.validation_criteria.len(), 2);
        assert_eq!(ticket.validation_criteria[0], "test passes");
        assert_eq!(ticket.validation_criteria[1], "lint clean");
    }

    #[test]
    fn parse_validation_criteria_empty_when_absent() {
        let content =
            "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Test\n";
        let ticket = Ticket::parse_str(content, Path::new("t.md")).unwrap();
        assert!(ticket.validation_criteria.is_empty());
    }

    #[test]
    fn set_validation_criteria_roundtrip() {
        let content =
            "---\nid: \"01\"\ntitle: \"Test\"\nstatus: open\nblocked_by: []\n---\n\n# Test\n";
        let mut file = TicketFile::parse_str(content, Path::new("t.md")).unwrap();
        file.set_validation_criteria(&["cargo test passes", "clippy clean"]);
        let serialized = file.serialize();
        let reparsed = Ticket::parse_str(&serialized, Path::new("t.md")).unwrap();
        assert_eq!(reparsed.validation_criteria.len(), 2);
        assert_eq!(reparsed.validation_criteria[0], "cargo test passes");
        assert_eq!(reparsed.validation_criteria[1], "clippy clean");
    }
}

#[cfg(test)]
mod agent_eligibility_tests {
    use super::*;

    #[test]
    fn agent_eligibility_boundary_and_roundtrip() {
        let path = Path::new("agents.md");
        assert_eq!(
            AgentEligibility::parse(None, path).unwrap(),
            AgentEligibility::Any
        );
        for (raw, expected) in [
            ("[kiro, claude]", vec!["claude", "kiro"]),
            ("[\"!kiro\", \"!claude\"]", vec!["!claude", "!kiro"]),
            ("\n  - codex", vec!["codex"]),
        ] {
            let policy = AgentEligibility::parse(Some(raw), path).unwrap();
            assert_eq!(policy.signed_values(), expected);
            let content = "---\nid: 01\ntitle: test\nstatus: open\nblocked_by: []\n---\n";
            let mut file = TicketFile::parse_str(content, path).unwrap();
            file.set_agent_eligibility(&policy);
            assert_eq!(
                Ticket::parse_str(&file.serialize(), path)
                    .unwrap()
                    .agent_eligibility,
                policy
            );
            file.set_agent_eligibility(&AgentEligibility::Any);
            assert!(file.get("agents").is_none());
        }
        for raw in [
            "[]",
            "[codex, codex]",
            "[Codex]",
            "[a_b]",
            "[codex, !claude]",
            "[\"\"]",
            "[!]",
            "[codex,]",
            "codex",
            "[codex",
            "",
        ] {
            assert!(AgentEligibility::parse(Some(raw), path).is_err(), "{raw}");
        }
    }

    #[test]
    fn agent_eligibility_matcher_is_exhaustive() {
        let codex = AgentId::parse("codex").unwrap();
        let claude = AgentId::parse("claude").unwrap();
        let allow = AgentEligibility::allow(&["codex".into()]).unwrap();
        let exclude = AgentEligibility::exclude(&["codex".into()]).unwrap();
        for identity in [None, Some(&codex), Some(&claude)] {
            assert_eq!(AgentEligibility::Any.check(identity), Ok(()));
        }
        assert_eq!(
            allow.check(None),
            Err(AgentEligibilityMismatch::IdentityRequired)
        );
        assert_eq!(
            exclude.check(None),
            Err(AgentEligibilityMismatch::IdentityRequired)
        );
        assert_eq!(
            allow.check(Some(&claude)),
            Err(AgentEligibilityMismatch::NotInAllowList)
        );
        assert_eq!(
            exclude.check(Some(&codex)),
            Err(AgentEligibilityMismatch::ExplicitlyExcluded)
        );
        assert_eq!(allow.check(Some(&codex)), Ok(()));
        assert_eq!(exclude.check(Some(&claude)), Ok(()));
    }
}
