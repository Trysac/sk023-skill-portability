// The README is the crate documentation, so its usage example runs as a doc test.
#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

use std::collections::BTreeMap;
use std::fmt::{self, Write};
use std::fs;
use std::path::{Path, PathBuf};

/// Raw versioned JSON table of supported targets.
pub const TARGETS_JSON: &str = include_str!("targets.json");

/// Verification date embedded in the versioned target compatibility table.
pub const MATRIX_VERIFIED_DATE: &str = "2025-05-01";

/// Version identifier of the target compatibility table.
pub const MATRIX_VERSION: &str = "2025.05";

/// Maximum allowed file size in bytes (1 MiB) for untrusted skill files.
pub const MAX_FILE_BYTES: u64 = 1_048_576;

/// Maximum allowed directory traversal depth.
pub const MAX_DIRECTORY_DEPTH: usize = 16;

/// Maximum number of files inspected in a single skill folder.
pub const MAX_SKILL_FILES: usize = 512;

/// Supported agent targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Target {
    /// Claude Code (`.claude/skills/<name>/SKILL.md`).
    Claude,
    /// `OpenAI` Codex CLI (`.codex/skills/<name>/SKILL.md`).
    Codex,
    /// Cursor (`.cursor/rules/<name>/SKILL.md` + `.mdc` rule metadata).
    Cursor,
}

impl Target {
    /// Parses a target identifier (`claude`, `codex`, or `cursor`).
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownTarget`] if the name does not match a known target.
    pub fn parse(raw: &str) -> Result<Self, Error> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "claude" | "claude-code" => Ok(Self::Claude),
            "codex" => Ok(Self::Codex),
            "cursor" => Ok(Self::Cursor),
            other => Err(Error::UnknownTarget(truncate_input(other))),
        }
    }

    /// Canonical lowercase identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Cursor => "cursor",
        }
    }

    /// Human-readable display name.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
            Self::Cursor => "Cursor",
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Output rendering format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    /// Structured JSON output.
    Json,
    /// Human-readable Markdown output.
    Markdown,
}

impl OutputFormat {
    /// Parses `json` or `md` (also accepts `markdown`).
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidFormat`] when the format string is not recognized.
    pub fn parse(raw: &str) -> Result<Self, Error> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "json" => Ok(Self::Json),
            "md" | "markdown" => Ok(Self::Markdown),
            other => Err(Error::InvalidFormat(truncate_input(other))),
        }
    }
}

/// Rule identifiers defined by `sk023-skill-portability`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleId {
    /// `SK023-R01`: Frontmatter field unsupported by the target agent.
    R01UnsupportedFrontmatter,
    /// `SK023-R02`: Absolute or tool-specific path inside the skill body.
    R02NonPortablePath,
    /// `SK023-R03`: Symlink present inside skill directory (replaced by real copy on convert).
    R03SymlinkPresent,
    /// `SK023-R04`: Script extension or shebang not portable to Windows.
    R04NonPortableScript,
    /// `SK023-R05`: Cursor rule lacks required metadata (`globs` or `alwaysApply`).
    R05CursorMissingMetadata,
    /// `SK023-R06`: Skill folder name differs from frontmatter `name`.
    R06FolderNameMismatch,
}

impl RuleId {
    /// Stable string code for the rule.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::R01UnsupportedFrontmatter => "SK023-R01",
            Self::R02NonPortablePath => "SK023-R02",
            Self::R03SymlinkPresent => "SK023-R03",
            Self::R04NonPortableScript => "SK023-R04",
            Self::R05CursorMissingMetadata => "SK023-R05",
            Self::R06FolderNameMismatch => "SK023-R06",
        }
    }

    /// Short human description of the rule.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::R01UnsupportedFrontmatter => "Frontmatter field not supported by target",
            Self::R02NonPortablePath => "Absolute or tool-specific path in body",
            Self::R03SymlinkPresent => "Symlink present in skill folder",
            Self::R04NonPortableScript => "Script extension or shebang not portable to Windows",
            Self::R05CursorMissingMetadata => "Cursor rule missing required metadata",
            Self::R06FolderNameMismatch => "Folder name does not match frontmatter name",
        }
    }
}

impl fmt::Display for RuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A single portability finding or conversion loss.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    /// Rule identifier.
    pub rule: RuleId,
    /// Relative POSIX path within the skill folder.
    pub file: String,
    /// 1-based line number (or 1 for file-level findings).
    pub line: usize,
    /// Actionable message.
    pub message: String,
}

/// Report returned by [`validate_skill`] and [`convert_skill`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortabilityReport {
    /// Operation performed (`validate` or `convert`).
    pub operation: String,
    /// Target agent evaluated.
    pub target: Target,
    /// Skill name discovered in frontmatter (if any).
    pub skill_name: Option<String>,
    /// Sorted, deterministic list of findings.
    pub findings: Vec<Finding>,
}

impl PortabilityReport {
    /// Process exit code: `0` when `findings` is empty, `1` when findings exist.
    #[must_use]
    pub const fn exit_code(&self) -> i32 {
        if self.findings.is_empty() { 0 } else { 1 }
    }

    /// Renders the report in the requested [`OutputFormat`].
    #[must_use]
    pub fn render(&self, format: OutputFormat) -> String {
        match format {
            OutputFormat::Json => self.to_json(),
            OutputFormat::Markdown => self.to_markdown(),
        }
    }

    fn to_json(&self) -> String {
        let mut out = String::new();
        out.push_str("{\n");
        let _ = writeln!(
            out,
            "  \"operation\": \"{}\",",
            json_escape(&self.operation)
        );
        let _ = writeln!(out, "  \"target\": \"{}\",", self.target.as_str());
        match &self.skill_name {
            Some(name) => {
                let _ = writeln!(out, "  \"skill_name\": \"{}\",", json_escape(name));
            }
            None => out.push_str("  \"skill_name\": null,\n"),
        }
        let _ = writeln!(
            out,
            "  \"status\": \"{}\",",
            if self.findings.is_empty() {
                "ok"
            } else {
                "findings"
            }
        );
        let _ = writeln!(out, "  \"finding_count\": {},", self.findings.len());
        out.push_str("  \"findings\": [");
        if self.findings.is_empty() {
            out.push_str("]\n");
        } else {
            out.push('\n');
            for (idx, f) in self.findings.iter().enumerate() {
                out.push_str("    {\n");
                let _ = writeln!(out, "      \"rule\": \"{}\",", f.rule.as_str());
                let _ = writeln!(out, "      \"file\": \"{}\",", json_escape(&f.file));
                let _ = writeln!(out, "      \"line\": {},", f.line);
                let _ = writeln!(out, "      \"message\": \"{}\"", json_escape(&f.message));
                if idx + 1 == self.findings.len() {
                    out.push_str("    }\n");
                } else {
                    out.push_str("    },\n");
                }
            }
            out.push_str("  ]\n");
        }
        out.push_str("}\n");
        out
    }

    fn to_markdown(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "# Skill Portability Report ({} -> {})\n",
            self.operation, self.target
        );
        if self.findings.is_empty() {
            out.push_str("Status: **OK** (0 findings)\n");
            return out;
        }
        let _ = writeln!(
            out,
            "Status: **FAIL** ({} finding(s))\n",
            self.findings.len()
        );
        out.push_str("| Rule | File | Line | Message |\n");
        out.push_str("|---|---|---|---|\n");
        for f in &self.findings {
            let _ = writeln!(
                out,
                "| `{}` | `{}` | {} | {} |",
                f.rule.as_str(),
                f.file,
                f.line,
                f.message.replace('|', "\\|")
            );
        }
        out
    }
}

/// Versioned specification for one target agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetSpec {
    /// Target enum variant.
    pub target: Target,
    /// Standard folder layout pattern.
    pub skill_dir_pattern: &'static str,
    /// Primary entry file name.
    pub entry_file: &'static str,
    /// Frontmatter fields accepted by this target.
    pub supported_frontmatter: &'static [&'static str],
    /// Frontmatter fields required by this target.
    pub required_frontmatter: &'static [&'static str],
}

/// Returns the versioned target specification table.
#[must_use]
pub fn target_specs() -> Vec<TargetSpec> {
    // Assert at runtime that the embedded JSON table holds the expected version date.
    debug_assert!(TARGETS_JSON.contains(MATRIX_VERIFIED_DATE));
    vec![
        TargetSpec {
            target: Target::Claude,
            skill_dir_pattern: ".claude/skills/<name>/SKILL.md",
            entry_file: "SKILL.md",
            supported_frontmatter: &[
                "name",
                "description",
                "allowed-tools",
                "model",
                "version",
                "license",
            ],
            required_frontmatter: &["name", "description"],
        },
        TargetSpec {
            target: Target::Codex,
            skill_dir_pattern: ".codex/skills/<name>/SKILL.md",
            entry_file: "SKILL.md",
            supported_frontmatter: &["name", "description", "version", "license"],
            required_frontmatter: &["name", "description"],
        },
        TargetSpec {
            target: Target::Cursor,
            skill_dir_pattern: ".cursor/rules/<name>/SKILL.md",
            entry_file: "SKILL.md",
            supported_frontmatter: &[
                "name",
                "description",
                "globs",
                "alwaysApply",
                "version",
                "license",
            ],
            required_frontmatter: &["name", "description", "globs", "alwaysApply"],
        },
    ]
}

/// Looks up the [`TargetSpec`] for `target`.
///
/// # Panics
///
/// Panics if the internal `target_specs()` list does not define a specification for `target`.
#[must_use]
pub fn spec_for(target: Target) -> TargetSpec {
    target_specs()
        .into_iter()
        .find(|s| s.target == target)
        .expect("every Target variant has a spec")
}

/// Renders the versioned compatibility matrix in JSON or Markdown.
#[must_use]
pub fn render_matrix(format: OutputFormat) -> String {
    match format {
        OutputFormat::Json => TARGETS_JSON.to_string(),
        OutputFormat::Markdown => {
            let mut out = String::new();
            out.push_str("# Skill Portability Compatibility Matrix\n\n");
            let _ = writeln!(
                out,
                "Table version: `{MATRIX_VERSION}` (verified: `{MATRIX_VERIFIED_DATE}`)\n"
            );
            out.push_str(
                "| Target | Layout | Supported Frontmatter | Required Frontmatter | Symlinks |\n",
            );
            out.push_str("|---|---|---|---|---|\n");
            for spec in target_specs() {
                let _ = writeln!(
                    out,
                    "| {} (`{}`) | `{}` | `{}` | `{}` | Copy required (no Windows symlinks) |",
                    spec.target.display_name(),
                    spec.target.as_str(),
                    spec.skill_dir_pattern,
                    spec.supported_frontmatter.join("`, `"),
                    spec.required_frontmatter.join("`, `"),
                );
            }
            out
        }
    }
}

/// Library and CLI error type.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Unknown target name.
    UnknownTarget(String),
    /// Unknown output format.
    InvalidFormat(String),
    /// Missing or invalid CLI arguments.
    Usage(String),
    /// Skill directory or `SKILL.md` is missing or unreadable.
    Io(String),
    /// Input exceeds safety size or depth limit.
    LimitExceeded(String),
    /// `SKILL.md` is missing valid YAML frontmatter.
    InvalidFrontmatter(String),
}

impl Error {
    /// Stable machine-readable error code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::UnknownTarget(_) => "E_UNKNOWN_TARGET",
            Self::InvalidFormat(_) => "E_INVALID_FORMAT",
            Self::Usage(_) => "E_USAGE",
            Self::Io(_) => "E_IO",
            Self::LimitExceeded(_) => "E_LIMIT_EXCEEDED",
            Self::InvalidFrontmatter(_) => "E_INVALID_FRONTMATTER",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTarget(t) => write!(f, "[{}] unknown target: {t}", self.code()),
            Self::InvalidFormat(fmt_str) => {
                write!(f, "[{}] invalid format: {fmt_str}", self.code())
            }
            Self::Usage(msg) => write!(f, "[{}] usage error: {msg}", self.code()),
            Self::Io(msg) => write!(f, "[{}] I/O error: {msg}", self.code()),
            Self::LimitExceeded(msg) => write!(f, "[{}] limit exceeded: {msg}", self.code()),
            Self::InvalidFrontmatter(msg) => {
                write!(f, "[{}] invalid frontmatter: {msg}", self.code())
            }
        }
    }
}

impl std::error::Error for Error {}

fn truncate_input(s: &str) -> String {
    const MAX_ERR_LEN: usize = 160;
    if s.chars().count() <= MAX_ERR_LEN {
        s.to_string()
    } else {
        let prefix: String = s.chars().take(MAX_ERR_LEN).collect();
        format!("{prefix}...")
    }
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

#[derive(Debug, Clone)]
struct FrontmatterField {
    key: String,
    val: String,
    raw_val: String,
    line: usize,
}

#[derive(Debug, Clone)]
struct ParsedSkillMd {
    fields: Vec<FrontmatterField>,
    body_start_line: usize,
    body: String,
}

fn parse_skill_md(content: &str) -> Result<ParsedSkillMd, Error> {
    let normalized = content.replace("\r\n", "\n");
    let mut lines = normalized.lines().enumerate();
    let Some((_, first)) = lines.next() else {
        return Err(Error::InvalidFrontmatter("SKILL.md is empty".to_string()));
    };
    if first.trim() != "---" {
        return Err(Error::InvalidFrontmatter(
            "SKILL.md must start with YAML frontmatter delimiter '---'".to_string(),
        ));
    }
    let mut fields = Vec::new();
    let mut end_idx = None;
    for (idx, line) in lines {
        if line.trim() == "---" {
            end_idx = Some(idx);
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_string();
            let raw_val = v.trim().to_string();
            let val = raw_val.trim_matches('"').trim_matches('\'').to_string();
            if !key.is_empty() {
                fields.push(FrontmatterField {
                    key,
                    val,
                    raw_val,
                    line: idx + 1,
                });
            }
        }
    }
    let Some(close_idx) = end_idx else {
        return Err(Error::InvalidFrontmatter(
            "unclosed YAML frontmatter in SKILL.md".to_string(),
        ));
    };
    let all_lines: Vec<&str> = normalized.lines().collect();
    let body_lines = if close_idx + 1 < all_lines.len() {
        &all_lines[close_idx + 1..]
    } else {
        &[][..]
    };
    Ok(ParsedSkillMd {
        fields,
        body_start_line: close_idx + 2,
        body: body_lines.join("\n"),
    })
}

/// Validates a skill directory against `target` without modifying any files.
///
/// # Errors
///
/// Returns [`Error`] if the skill directory does not exist, `SKILL.md` is missing or malformed,
/// or size/depth limits are exceeded.
pub fn validate_skill(skill_dir: &Path, target: Target) -> Result<PortabilityReport, Error> {
    if !skill_dir.exists() {
        return Err(Error::Io(format!(
            "skill directory does not exist: {}",
            truncate_input(&skill_dir.display().to_string())
        )));
    }
    let skill_md_path = skill_dir.join("SKILL.md");
    if !skill_md_path.exists() {
        return Err(Error::Io("missing SKILL.md in skill directory".to_string()));
    }
    let meta = fs::symlink_metadata(&skill_md_path)
        .map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(Error::LimitExceeded(
            "SKILL.md exceeds maximum size limit of 1 MiB".to_string(),
        ));
    }
    let raw_md = fs::read_to_string(&skill_md_path)
        .map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
    let parsed = parse_skill_md(&raw_md)?;
    let spec = spec_for(target);

    let mut findings = Vec::new();
    let mut field_map = BTreeMap::new();
    for f in &parsed.fields {
        field_map.insert(f.key.as_str(), (f.val.as_str(), f.line));
        if !spec.supported_frontmatter.contains(&f.key.as_str()) {
            findings.push(Finding {
                rule: RuleId::R01UnsupportedFrontmatter,
                file: "SKILL.md".to_string(),
                line: f.line,
                message: format!(
                    "Frontmatter field '{}' is not supported by target '{}'",
                    f.key,
                    target.as_str()
                ),
            });
        }
    }

    let skill_name = field_map.get("name").map(|(v, _)| (*v).to_string());
    if let Some((name_val, name_line)) = field_map.get("name")
        && let Some(folder_os) = skill_dir.file_name()
    {
        let folder_name = folder_os.to_string_lossy();
        if !name_val.is_empty() && folder_name != *name_val {
            findings.push(Finding {
                rule: RuleId::R06FolderNameMismatch,
                file: "SKILL.md".to_string(),
                line: *name_line,
                message: format!(
                    "Skill folder name '{folder_name}' does not match frontmatter name '{name_val}'"
                ),
            });
        }
    }

    if target == Target::Cursor {
        for req in spec.required_frontmatter {
            let missing = match field_map.get(req) {
                None => true,
                Some((val, _)) => val.trim().is_empty(),
            };
            if missing {
                findings.push(Finding {
                    rule: RuleId::R05CursorMissingMetadata,
                    file: "SKILL.md".to_string(),
                    line: 1,
                    message: format!("Cursor rule requires frontmatter metadata field '{req}'"),
                });
            }
        }
    }

    scan_body_paths(&parsed.body, parsed.body_start_line, &mut findings);

    let mut file_count = 0usize;
    walk_skill_dir(skill_dir, skill_dir, 0, &mut file_count, &mut findings)?;

    findings.sort();
    findings.dedup();

    Ok(PortabilityReport {
        operation: "validate".to_string(),
        target,
        skill_name,
        findings,
    })
}

fn scan_body_paths(body: &str, start_line: usize, findings: &mut Vec<Finding>) {
    for (offset, line) in body.lines().enumerate() {
        let line_no = start_line + offset;
        if let Some(hit) = detect_non_portable_path(line) {
            findings.push(Finding {
                rule: RuleId::R02NonPortablePath,
                file: "SKILL.md".to_string(),
                line: line_no,
                message: format!("Non-portable or tool-specific path '{hit}' in skill body"),
            });
        }
    }
}

fn detect_non_portable_path(line: &str) -> Option<String> {
    let tool_markers = [
        "~/.claude/",
        "~/.codex/",
        "~/.cursor/",
        ".claude/skills/",
        ".codex/skills/",
        ".cursor/rules/",
        "/Users/",
        "/home/",
        "C:\\",
        "c:\\",
    ];
    for marker in tool_markers {
        if let Some(idx) = line.find(marker) {
            let tail = &line[idx..];
            let token: String = tail
                .chars()
                .take_while(|c| {
                    !c.is_whitespace()
                        && !matches!(c, '`' | '"' | '\'' | ')' | ']' | '>' | ',' | ';')
                })
                .collect();
            return Some(if token.is_empty() {
                marker.to_string()
            } else {
                token
            });
        }
    }
    None
}

fn walk_skill_dir(
    root: &Path,
    current: &Path,
    depth: usize,
    file_count: &mut usize,
    findings: &mut Vec<Finding>,
) -> Result<(), Error> {
    if depth > MAX_DIRECTORY_DEPTH {
        return Err(Error::LimitExceeded(
            "directory traversal exceeded maximum depth of 16".to_string(),
        ));
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(current).map_err(|e| Error::Io(truncate_input(&e.to_string())))? {
        let entry = entry.map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
        entries.push(entry.path());
    }
    entries.sort();

    for path in entries {
        *file_count += 1;
        if *file_count > MAX_SKILL_FILES {
            return Err(Error::LimitExceeded(
                "skill folder exceeds maximum file count limit of 512".to_string(),
            ));
        }
        let rel = relative_posix(root, &path);
        let meta =
            fs::symlink_metadata(&path).map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
        if meta.file_type().is_symlink() {
            findings.push(Finding {
                rule: RuleId::R03SymlinkPresent,
                file: rel,
                line: 1,
                message: "Symlink detected; symlinks fail on Windows and must be replaced with real file copies".to_string(),
            });
            continue;
        }
        if meta.is_dir() {
            walk_skill_dir(root, &path, depth + 1, file_count, findings)?;
        } else if meta.is_file() {
            if meta.len() > MAX_FILE_BYTES {
                return Err(Error::LimitExceeded(format!(
                    "file '{rel}' exceeds maximum size limit of 1 MiB"
                )));
            }
            check_script_portability(&path, &rel, findings)?;
        }
    }
    Ok(())
}

fn check_script_portability(
    path: &Path,
    rel: &str,
    findings: &mut Vec<Finding>,
) -> Result<(), Error> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_script_dir = rel.starts_with("scripts/");
    let non_portable_exts = ["bash", "zsh", "fish", "csh", "ksh", "command"];
    if non_portable_exts.contains(&ext.as_str()) {
        findings.push(Finding {
            rule: RuleId::R04NonPortableScript,
            file: rel.to_string(),
            line: 1,
            message: format!(
                "Script extension '.{ext}' is not portable to Windows; prefer portable scripts or POSIX sh with cross-platform fallback"
            ),
        });
        return Ok(());
    }
    if is_script_dir || matches!(ext.as_str(), "sh" | "py" | "rb" | "pl" | "") {
        let bytes = fs::read(path).map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
        if let Ok(text) = std::str::from_utf8(&bytes)
            && let Some(first_line) = text.lines().next()
            && first_line.starts_with("#!")
        {
            let lower = first_line.to_ascii_lowercase();
            if lower.contains("bash")
                || lower.contains("zsh")
                || lower.contains("fish")
                || lower.starts_with("#!/bin/sh")
            {
                findings.push(Finding {
                    rule: RuleId::R04NonPortableScript,
                    file: rel.to_string(),
                    line: 1,
                    message: format!(
                        "Non-portable Unix shebang '{}' in script; fails on native Windows",
                        first_line.trim()
                    ),
                });
            }
        }
    }
    Ok(())
}

/// Converts a skill directory to `target` inside `out_dir`, replacing symlinks with real file copies,
/// filtering unsupported frontmatter fields, and reporting any conversion losses or findings.
///
/// The source directory `skill_dir` is never modified.
///
/// # Errors
///
/// Returns [`Error`] if `skill_dir` cannot be read, `out_dir` cannot be created, or limits are exceeded.
pub fn convert_skill(
    skill_dir: &Path,
    target: Target,
    out_dir: &Path,
) -> Result<PortabilityReport, Error> {
    let mut report = validate_skill(skill_dir, target)?;
    report.operation = "convert".to_string();

    let skill_md_path = skill_dir.join("SKILL.md");
    let raw_md = fs::read_to_string(&skill_md_path)
        .map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
    let parsed = parse_skill_md(&raw_md)?;
    let spec = spec_for(target);

    fs::create_dir_all(out_dir).map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
    copy_tree_dereferencing(skill_dir, skill_dir, out_dir, 0)?;

    let converted_md = render_converted_skill_md(&parsed, &spec);
    let out_skill_md = out_dir.join("SKILL.md");
    fs::write(&out_skill_md, &converted_md)
        .map_err(|e| Error::Io(truncate_input(&e.to_string())))?;

    if target == Target::Cursor {
        let cursor_mdc = out_dir.join("RULE.mdc");
        fs::write(&cursor_mdc, &converted_md)
            .map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
    }

    Ok(report)
}

fn render_converted_skill_md(parsed: &ParsedSkillMd, spec: &TargetSpec) -> String {
    let mut out = String::new();
    out.push_str("---\n");
    for f in &parsed.fields {
        if spec.supported_frontmatter.contains(&f.key.as_str()) {
            if f.raw_val.is_empty() {
                let _ = writeln!(out, "{}:", f.key);
            } else {
                let _ = writeln!(out, "{}: {}", f.key, f.raw_val);
            }
        }
    }
    out.push_str("---\n");
    if !parsed.body.is_empty() {
        out.push_str(&parsed.body);
        if !parsed.body.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

fn copy_tree_dereferencing(
    root: &Path,
    current: &Path,
    out_root: &Path,
    depth: usize,
) -> Result<(), Error> {
    if depth > MAX_DIRECTORY_DEPTH {
        return Err(Error::LimitExceeded(
            "directory traversal exceeded maximum depth of 16".to_string(),
        ));
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(current).map_err(|e| Error::Io(truncate_input(&e.to_string())))? {
        let entry = entry.map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
        entries.push(entry.path());
    }
    entries.sort();

    for path in entries {
        let rel = path
            .strip_prefix(root)
            .map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
        let dest = out_root.join(rel);
        // Follow symlink via `fs::metadata` so symlinks become regular files/dirs in `out_root`.
        let target_meta =
            fs::metadata(&path).map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
        if target_meta.is_dir() {
            fs::create_dir_all(&dest).map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
            copy_tree_dereferencing(root, &path, out_root, depth + 1)?;
        } else if target_meta.is_file() {
            if target_meta.len() > MAX_FILE_BYTES {
                return Err(Error::LimitExceeded(
                    "file exceeds maximum size limit of 1 MiB".to_string(),
                ));
            }
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
            }
            fs::copy(&path, &dest).map_err(|e| Error::Io(truncate_input(&e.to_string())))?;
        }
    }
    Ok(())
}

fn relative_posix(root: &Path, path: &Path) -> String {
    let rel: PathBuf = path.strip_prefix(root).unwrap_or(path).to_path_buf();
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Runs the CLI command-line interface from an iterator of arguments (excluding `argv[0]`).
///
/// Returns `(exit_code, stdout, stderr)` so both the binary and integration tests can execute
/// the CLI deterministically without spawning a subprocess.
#[must_use]
pub fn run_cli<I, S>(args: I) -> (i32, String, String)
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let collected: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();
    match execute_cli(&collected) {
        Ok((code, stdout)) => (code, stdout, String::new()),
        Err(err) => (2, String::new(), format!("{err}\n")),
    }
}

fn cli_matrix(args: &[String]) -> Result<(i32, String), Error> {
    let mut format = OutputFormat::Markdown;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--format" => {
                i += 1;
                let Some(val) = args.get(i) else {
                    return Err(Error::Usage("missing value for --format".to_string()));
                };
                format = OutputFormat::parse(val)?;
            }
            other => {
                return Err(Error::Usage(format!(
                    "unexpected argument to matrix: {}",
                    truncate_input(other)
                )));
            }
        }
        i += 1;
    }
    Ok((0, render_matrix(format)))
}

fn cli_validate(args: &[String]) -> Result<(i32, String), Error> {
    let mut dir: Option<PathBuf> = None;
    let mut target: Option<Target> = None;
    let mut format = OutputFormat::Markdown;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--target" | "--to" => {
                i += 1;
                let Some(val) = args.get(i) else {
                    return Err(Error::Usage("missing value for --target".to_string()));
                };
                target = Some(Target::parse(val)?);
            }
            "--format" => {
                i += 1;
                let Some(val) = args.get(i) else {
                    return Err(Error::Usage("missing value for --format".to_string()));
                };
                format = OutputFormat::parse(val)?;
            }
            flag if flag.starts_with('-') => {
                return Err(Error::Usage(format!(
                    "unknown flag for validate: {}",
                    truncate_input(flag)
                )));
            }
            positional => {
                if dir.is_some() {
                    return Err(Error::Usage(
                        "validate accepts only one directory argument".to_string(),
                    ));
                }
                dir = Some(PathBuf::from(positional));
            }
        }
        i += 1;
    }
    let Some(skill_dir) = dir else {
        return Err(Error::Usage("missing <dir> for validate".to_string()));
    };
    let Some(tgt) = target else {
        return Err(Error::Usage(
            "missing --target <claude|codex|cursor> for validate".to_string(),
        ));
    };
    let report = validate_skill(&skill_dir, tgt)?;
    Ok((report.exit_code(), report.render(format)))
}

fn cli_convert(args: &[String]) -> Result<(i32, String), Error> {
    let mut dir: Option<PathBuf> = None;
    let mut target: Option<Target> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut format = OutputFormat::Markdown;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--to" | "--target" => {
                i += 1;
                let Some(val) = args.get(i) else {
                    return Err(Error::Usage("missing value for --to".to_string()));
                };
                target = Some(Target::parse(val)?);
            }
            "--out" => {
                i += 1;
                let Some(val) = args.get(i) else {
                    return Err(Error::Usage("missing value for --out".to_string()));
                };
                out_dir = Some(PathBuf::from(val));
            }
            "--format" => {
                i += 1;
                let Some(val) = args.get(i) else {
                    return Err(Error::Usage("missing value for --format".to_string()));
                };
                format = OutputFormat::parse(val)?;
            }
            flag if flag.starts_with('-') => {
                return Err(Error::Usage(format!(
                    "unknown flag for convert: {}",
                    truncate_input(flag)
                )));
            }
            positional => {
                if dir.is_some() {
                    return Err(Error::Usage(
                        "convert accepts only one source directory argument".to_string(),
                    ));
                }
                dir = Some(PathBuf::from(positional));
            }
        }
        i += 1;
    }
    let Some(skill_dir) = dir else {
        return Err(Error::Usage("missing <skill-dir> for convert".to_string()));
    };
    let Some(tgt) = target else {
        return Err(Error::Usage(
            "missing --to <claude|codex|cursor> for convert".to_string(),
        ));
    };
    let Some(out) = out_dir else {
        return Err(Error::Usage("missing --out <dir> for convert".to_string()));
    };
    let report = convert_skill(&skill_dir, tgt, &out)?;
    Ok((report.exit_code(), report.render(format)))
}

fn execute_cli(args: &[String]) -> Result<(i32, String), Error> {
    let Some(subcmd) = args.first().map(String::as_str) else {
        return Err(Error::Usage(
            "expected subcommand: matrix, convert, or validate".to_string(),
        ));
    };
    match subcmd {
        "matrix" => cli_matrix(args),
        "validate" => cli_validate(args),
        "convert" => cli_convert(args),
        "--help" | "-h" | "help" => Ok((
            0,
            "Usage:\n  sp matrix [--format json|md]\n  sp convert <skill-dir> --to <claude|codex|cursor> --out <dir> [--format json|md]\n  sp validate <dir> --target <claude|codex|cursor> [--format json|md]\n"
                .to_string(),
        )),
        other => Err(Error::Usage(format!(
            "unknown subcommand: {}",
            truncate_input(other)
        ))),
    }
}
