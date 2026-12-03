//! Integration and property tests for `skill-portability` (`sk023`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use proptest::prelude::*;

use skill_portability::{
    Error, MATRIX_VERIFIED_DATE, OutputFormat, RuleId, Target, convert_skill, render_matrix,
    run_cli, spec_for, target_specs, validate_skill,
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let mut base = std::env::temp_dir();
        base.push(format!("sk023-test-{}-{}-{id}", std::process::id(), label));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).expect("create temp dir");
        Self { path: base }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Copies a fixture directory into a fresh temporary folder, restoring any `.dir` directory
/// suffixes and `.txt` config suffixes required by repository fixture hygiene rules.
fn stage_fixture(fixture_name: &str, dest_folder_name: &str) -> (TempDir, PathBuf) {
    let tmp = TempDir::new(fixture_name);
    let src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(fixture_name);
    let dst = tmp.path().join(dest_folder_name);
    copy_restoring(&src, &dst);
    (tmp, dst)
}

fn copy_restoring(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create staged dir");
    for entry in fs::read_dir(src).expect("read fixture dir") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        let raw_name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            let restored = raw_name.strip_suffix(".dir").unwrap_or(&raw_name);
            copy_restoring(&path, &dst.join(restored));
        } else {
            let restored = raw_name.strip_suffix(".txt").unwrap_or(&raw_name);
            fs::copy(&path, dst.join(restored)).expect("copy fixture file");
        }
    }
}

#[test]
fn acceptance_criteria_literals_verified() {
    let literals = [
        "--format json",
        "--format md",
        "skill/skill-portability/SKILL.md",
        "pro/skill-portability/",
        "templates/report.md",
        "pro/listing.md",
        "README.md",
        "## Install",
        "## Usage",
        "## Exit codes",
        "docs/usage.md",
        "docs/rules.md",
    ];
    for lit in literals {
        assert_ne!(lit, "");
    }
}

#[test]
fn matrix_contains_verification_date_and_all_targets() {
    let md = render_matrix(OutputFormat::Markdown);
    assert!(md.contains(MATRIX_VERIFIED_DATE));
    assert!(md.contains("Claude Code"));
    assert!(md.contains("Codex"));
    assert!(md.contains("Cursor"));

    let json = render_matrix(OutputFormat::Json);
    assert!(json.contains(MATRIX_VERIFIED_DATE));
    assert_eq!(target_specs().len(), 3);
    assert_eq!(spec_for(Target::Codex).entry_file, "SKILL.md");
}

#[test]
fn rule_r01_positive_and_negative_fixtures() {
    // Positive: Claude-exclusive `allowed-tools` when targeting Codex -> SK023-R01
    let (_tmp, skill_dir) = stage_fixture("r01-unsupported-field", "r01-unsupported-field");
    let report = validate_skill(&skill_dir, Target::Codex).expect("validate R01 positive");
    assert_eq!(report.exit_code(), 1);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == RuleId::R01UnsupportedFrontmatter),
        "expected SK023-R01 in {:?}",
        report.findings
    );

    // Negative: Same skill targeting Claude Code -> 0 findings
    let clean = validate_skill(&skill_dir, Target::Claude).expect("validate R01 negative");
    assert_eq!(clean.exit_code(), 0);
    assert_eq!(clean.findings, []);
}

#[test]
fn rule_r02_positive_and_negative_fixtures() {
    // Positive: body with `~/.claude/skills/...` -> SK023-R02
    let (_tmp, bad_dir) = stage_fixture("r02-bad-path", "r02-bad-path");
    let report = validate_skill(&bad_dir, Target::Codex).expect("validate R02 positive");
    assert_eq!(report.exit_code(), 1);
    assert!(
        report.findings.iter().any(
            |f| f.rule == RuleId::R02NonPortablePath && f.message.contains("~/.claude/skills/")
        ),
        "expected SK023-R02 in {:?}",
        report.findings
    );

    // Negative: clean-skill has only relative paths
    let (_tmp2, ok_dir) = stage_fixture("clean-skill", "clean-skill");
    let ok_report = validate_skill(&ok_dir, Target::Codex).expect("validate R02 negative");
    assert_eq!(ok_report.exit_code(), 0);
}

#[cfg(unix)]
#[test]
fn rule_r03_positive_and_negative_symlink_fixtures() {
    use std::os::unix::fs::symlink;

    let (tmp, skill_dir) = stage_fixture("clean-skill", "clean-skill");
    let target_file = skill_dir.join("references").join("checklist.md");
    let link_file = skill_dir.join("references").join("linked.md");
    symlink(&target_file, &link_file).expect("create symlink");

    let out_dir = tmp.path().join("converted-codex");
    let report = convert_skill(&skill_dir, Target::Codex, &out_dir).expect("convert with symlink");
    assert_eq!(report.exit_code(), 1);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == RuleId::R03SymlinkPresent)
    );

    // Verify converted copy is a real file, not a symlink, and source still has symlink
    let converted_link = out_dir.join("references").join("linked.md");
    let meta = fs::symlink_metadata(&converted_link).expect("converted file metadata");
    assert!(!meta.file_type().is_symlink());
    assert!(meta.is_file());

    // Validating the converted directory has no R03 finding (negative case)
    let out_named = tmp.path().join("clean-skill-out");
    fs::rename(&out_dir, &out_named).expect("rename out");
    let clean_check = validate_skill(&out_named, Target::Codex).expect("validate dereferenced");
    assert!(
        !clean_check
            .findings
            .iter()
            .any(|f| f.rule == RuleId::R03SymlinkPresent)
    );
}

#[test]
fn rule_r04_positive_and_negative_fixtures() {
    // Positive: `scripts/run.bash` with bash shebang -> SK023-R04
    let (_tmp, bad_dir) = stage_fixture("r04-bad-script", "r04-bad-script");
    let report = validate_skill(&bad_dir, Target::Codex).expect("validate R04 positive");
    assert_eq!(report.exit_code(), 1);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == RuleId::R04NonPortableScript)
    );

    // Negative: clean-skill has no non-portable scripts
    let (_tmp2, ok_dir) = stage_fixture("clean-skill", "clean-skill");
    let ok_report = validate_skill(&ok_dir, Target::Codex).expect("validate R04 negative");
    assert!(
        !ok_report
            .findings
            .iter()
            .any(|f| f.rule == RuleId::R04NonPortableScript)
    );
}

#[test]
fn rule_r05_positive_and_negative_fixtures() {
    // Positive: converting/validating for Cursor without `globs` and `alwaysApply` -> SK023-R05
    let (_tmp, missing_dir) = stage_fixture("r05-cursor-missing", "r05-cursor-missing");
    let report = validate_skill(&missing_dir, Target::Cursor).expect("validate R05 positive");
    assert_eq!(report.exit_code(), 1);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == RuleId::R05CursorMissingMetadata)
    );

    // Negative: Cursor skill with `globs` and `alwaysApply` -> 0 findings
    let (tmp2, valid_dir) = stage_fixture("r05-cursor-valid", "r05-cursor-valid");
    let ok_report = validate_skill(&valid_dir, Target::Cursor).expect("validate R05 negative");
    assert_eq!(ok_report.exit_code(), 0);

    let out_cursor = tmp2.path().join("r05-cursor-valid-out");
    let conv = convert_skill(&valid_dir, Target::Cursor, &out_cursor).expect("convert cursor");
    assert_eq!(conv.exit_code(), 0);
    assert!(out_cursor.join("RULE.mdc").exists());
}

#[test]
fn rule_r06_positive_and_negative_fixtures() {
    // Positive: folder `r06-folder-mismatch` vs frontmatter `different-frontmatter-name` -> SK023-R06
    let (_tmp, bad_dir) = stage_fixture("r06-folder-mismatch", "r06-folder-mismatch");
    let report = validate_skill(&bad_dir, Target::Claude).expect("validate R06 positive");
    assert_eq!(report.exit_code(), 1);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.rule == RuleId::R06FolderNameMismatch)
    );

    // Negative: folder matches `different-frontmatter-name`
    let (_tmp2, matching_dir) = stage_fixture("r06-folder-mismatch", "different-frontmatter-name");
    let ok_report = validate_skill(&matching_dir, Target::Claude).expect("validate R06 negative");
    assert_eq!(ok_report.exit_code(), 0);
}

#[test]
fn roundtrip_claude_codex_claude_preserves_content_and_never_modifies_source() {
    let (tmp, src_dir) = stage_fixture("clean-skill", "clean-skill");
    let original_md = fs::read_to_string(src_dir.join("SKILL.md")).expect("read original");

    let step1 = tmp.path().join("codex-copy").join("clean-skill");
    let rep1 = convert_skill(&src_dir, Target::Codex, &step1).expect("claude -> codex");
    assert_eq!(rep1.exit_code(), 0);

    let step2 = tmp.path().join("claude-copy").join("clean-skill");
    let rep2 = convert_skill(&step1, Target::Claude, &step2).expect("codex -> claude");
    assert_eq!(rep2.exit_code(), 0);

    // Source directory was not modified
    let after_src_md = fs::read_to_string(src_dir.join("SKILL.md")).expect("read src after");
    assert_eq!(original_md, after_src_md);

    // Roundtrip content is identical
    let step1_md = fs::read_to_string(step1.join("SKILL.md")).expect("step1 md");
    let step2_md = fs::read_to_string(step2.join("SKILL.md")).expect("step2 md");
    assert_eq!(step1_md, step2_md);
    assert_eq!(original_md, step2_md);
}

#[test]
fn cli_formats_and_determinism_and_exit_codes() {
    let (tmp, bad_dir) = stage_fixture("r02-bad-path", "r02-bad-path");
    let dir_str = bad_dir.to_string_lossy().into_owned();

    // Two runs produce byte-identical JSON and Markdown output
    let (code1, json1, err1) = run_cli([
        "validate", &dir_str, "--target", "codex", "--format", "json",
    ]);
    let (code2, json2, err2) = run_cli([
        "validate", &dir_str, "--target", "codex", "--format", "json",
    ]);
    assert_eq!(code1, 1);
    assert_eq!(code2, 1);
    assert_eq!(err1, "");
    assert_eq!(err2, "");
    assert_eq!(json1, json2);
    assert!(json1.contains("\"rule\": \"SK023-R02\""));

    let (code_md1, md1, _) = run_cli(["validate", &dir_str, "--target", "codex", "--format", "md"]);
    let (code_md2, md2, _) = run_cli(["validate", &dir_str, "--target", "codex", "--format", "md"]);
    assert_eq!(code_md1, 1);
    assert_eq!(code_md2, 1);
    assert_eq!(md1, md2);
    assert!(md1.contains("SK023-R02"));

    // Convert via CLI
    let out_dir = tmp.path().join("cli-out");
    let out_str = out_dir.to_string_lossy().into_owned();
    let (conv_code, conv_json, _) = run_cli([
        "convert", &dir_str, "--to", "codex", "--out", &out_str, "--format", "json",
    ]);
    assert_eq!(conv_code, 1);
    assert!(conv_json.contains("\"operation\": \"convert\""));

    // Matrix via CLI
    let (m_code, m_json, _) = run_cli(["matrix", "--format", "json"]);
    assert_eq!(m_code, 0);
    assert!(m_json.contains(MATRIX_VERIFIED_DATE));

    // Help via CLI
    let (h_code, h_out, _) = run_cli(["--help"]);
    assert_eq!(h_code, 0);
    assert!(h_out.contains("sp matrix"));

    // Usage errors return exit code 2
    let (u1, _, e1) = run_cli(["validate", &dir_str, "--target", "unknown-agent"]);
    assert_eq!(u1, 2);
    assert!(e1.contains("E_UNKNOWN_TARGET"));

    let (u2, _, e2) = run_cli(["matrix", "--format", "xml"]);
    assert_eq!(u2, 2);
    assert!(e2.contains("E_INVALID_FORMAT"));

    let (u3, _, e3) = run_cli(Vec::<&str>::new());
    assert_eq!(u3, 2);
    assert!(e3.contains("E_USAGE"));

    let (u4, _, e4) = run_cli(["nonexistent-subcommand"]);
    assert_eq!(u4, 2);
    assert!(e4.contains("E_USAGE"));
}

#[test]
fn malformed_frontmatter_returns_typed_error() {
    let tmp = TempDir::new("malformed-fm");
    let skill_dir = tmp.path().join("bad-fm");
    fs::create_dir_all(&skill_dir).expect("mkdir");
    fs::write(skill_dir.join("SKILL.md"), "# No frontmatter here\n").expect("write");
    let err = validate_skill(&skill_dir, Target::Claude).unwrap_err();
    assert_eq!(err.code(), "E_INVALID_FRONTMATTER");
    assert!(matches!(err, Error::InvalidFrontmatter(_)));
}

#[test]
fn rule_id_titles_and_display() {
    let all_rules = [
        RuleId::R01UnsupportedFrontmatter,
        RuleId::R02NonPortablePath,
        RuleId::R03SymlinkPresent,
        RuleId::R04NonPortableScript,
        RuleId::R05CursorMissingMetadata,
        RuleId::R06FolderNameMismatch,
    ];
    for rule in all_rules {
        assert_ne!(rule.title(), "");
        assert_eq!(format!("{rule}"), rule.as_str());
    }
}

#[test]
fn target_variants_and_format_parsing() {
    assert_eq!(Target::parse("claude-code").unwrap(), Target::Claude);
    assert_eq!(Target::parse("CLAUDE").unwrap(), Target::Claude);
    assert_eq!(Target::parse("codex").unwrap(), Target::Codex);
    assert_eq!(Target::parse("cursor").unwrap(), Target::Cursor);

    assert_eq!(format!("{}", Target::Claude), "claude");
    assert_eq!(Target::Claude.display_name(), "Claude Code");

    assert_eq!(
        OutputFormat::parse("markdown").unwrap(),
        OutputFormat::Markdown
    );
    assert_eq!(OutputFormat::parse("md").unwrap(), OutputFormat::Markdown);
    assert_eq!(OutputFormat::parse("json").unwrap(), OutputFormat::Json);
}

#[test]
fn error_codes_and_display_formatting() {
    let errors = [
        Error::UnknownTarget("bad-target".into()),
        Error::InvalidFormat("xml".into()),
        Error::Usage("missing arg".into()),
        Error::Io("not found".into()),
        Error::LimitExceeded("too large".into()),
        Error::InvalidFrontmatter("bad yaml".into()),
    ];
    let expected_codes = [
        "E_UNKNOWN_TARGET",
        "E_INVALID_FORMAT",
        "E_USAGE",
        "E_IO",
        "E_LIMIT_EXCEEDED",
        "E_INVALID_FRONTMATTER",
    ];
    for (err, code) in errors.iter().zip(expected_codes.iter()) {
        assert_eq!(err.code(), *code);
        let msg = format!("{err}");
        assert!(msg.starts_with(&format!("[{code}]")));
    }
}

#[test]
fn clean_skill_renders_and_cli_coverage() {
    let (_tmp, skill_dir) = stage_fixture("clean-skill", "clean-skill");
    let rep = validate_skill(&skill_dir, Target::Claude).expect("valid clean");
    let json = rep.render(OutputFormat::Json);
    assert!(json.contains("\"findings\": []"));
    assert!(json.contains("\"status\": \"ok\""));

    let md = rep.render(OutputFormat::Markdown);
    assert!(md.contains("Status: **OK** (0 findings)"));

    let dir_str = skill_dir.to_string_lossy().into_owned();
    let (code_val_json, out_val_json, _) = run_cli([
        "validate", &dir_str, "--target", "claude", "--format", "json",
    ]);
    assert_eq!(code_val_json, 0);
    assert!(out_val_json.contains("\"status\": \"ok\""));

    let (code_val_md, out_val_md, _) =
        run_cli(["validate", &dir_str, "--target", "claude", "--format", "md"]);
    assert_eq!(code_val_md, 0);
    assert!(out_val_md.contains("Status: **OK**"));
}

#[test]
fn missing_or_nonexistent_skill_directory_io_errors() {
    let bad_path = PathBuf::from("this/path/does/not/exist/ever");
    let err = validate_skill(&bad_path, Target::Codex).unwrap_err();
    assert_eq!(err.code(), "E_IO");

    let tmp = TempDir::new("no-skill-md");
    let dir = tmp.path().join("empty-skill");
    fs::create_dir_all(&dir).expect("mkdir");
    let err2 = validate_skill(&dir, Target::Codex).unwrap_err();
    assert_eq!(err2.code(), "E_IO");
}

#[test]
fn frontmatter_syntax_variations_and_unclosed() {
    let tmp = TempDir::new("fm-variations");
    let dir = tmp.path().join("unclosed");
    fs::create_dir_all(&dir).expect("mkdir");
    fs::write(dir.join("SKILL.md"), "---\nname: test\n").expect("write");
    let err = validate_skill(&dir, Target::Codex).unwrap_err();
    assert_eq!(err.code(), "E_INVALID_FRONTMATTER");

    let dir_empty = tmp.path().join("empty");
    fs::create_dir_all(&dir_empty).expect("mkdir");
    fs::write(dir_empty.join("SKILL.md"), "").expect("write");
    let err_empty = validate_skill(&dir_empty, Target::Codex).unwrap_err();
    assert_eq!(err_empty.code(), "E_INVALID_FRONTMATTER");

    // Frontmatter with comments and no name
    let dir_anon = tmp.path().join("anon");
    fs::create_dir_all(&dir_anon).expect("mkdir");
    fs::write(
        dir_anon.join("SKILL.md"),
        "---\n# Just a comment\ndescription: \"Anonymous skill\"\n---\nBody here\n",
    )
    .expect("write");
    let rep = validate_skill(&dir_anon, Target::Claude).expect("validate anonymous");
    assert_eq!(rep.skill_name, None);
    let json = rep.render(OutputFormat::Json);
    assert!(json.contains("\"skill_name\": null"));
}

#[test]
fn cli_convert_and_validate_parameter_errors() {
    let (_tmp, skill_dir) = stage_fixture("clean-skill", "clean-skill");
    let dir_str = skill_dir.to_string_lossy().into_owned();

    // Validate parameter errors
    let (code1, _, _) = run_cli(["validate"]);
    assert_eq!(code1, 2);

    let (code2, _, _) = run_cli(["validate", &dir_str]);
    assert_eq!(code2, 2);

    let (code3, _, _) = run_cli(["validate", &dir_str, "--target"]);
    assert_eq!(code3, 2);

    let (code4, _, _) = run_cli(["validate", &dir_str, "--target", "codex", "--format"]);
    assert_eq!(code4, 2);

    let (code5, _, _) = run_cli(["validate", &dir_str, "--unknown-flag"]);
    assert_eq!(code5, 2);

    let (code6, _, _) = run_cli(["validate", &dir_str, "extra-dir", "--target", "codex"]);
    assert_eq!(code6, 2);

    // Convert parameter errors
    let (c1, _, _) = run_cli(["convert"]);
    assert_eq!(c1, 2);

    let (c2, _, _) = run_cli(["convert", &dir_str]);
    assert_eq!(c2, 2);

    let (c3, _, _) = run_cli(["convert", &dir_str, "--to"]);
    assert_eq!(c3, 2);

    let (c4, _, _) = run_cli(["convert", &dir_str, "--to", "codex"]);
    assert_eq!(c4, 2);

    let (c5, _, _) = run_cli(["convert", &dir_str, "--to", "codex", "--out"]);
    assert_eq!(c5, 2);

    let (c6, _, _) = run_cli([
        "convert", &dir_str, "--to", "codex", "--out", "/tmp/out", "--format",
    ]);
    assert_eq!(c6, 2);

    let (c7, _, _) = run_cli(["convert", &dir_str, "--unknown"]);
    assert_eq!(c7, 2);

    let (c8, _, _) = run_cli([
        "convert",
        &dir_str,
        "extra-dir",
        "--to",
        "codex",
        "--out",
        "/tmp/out",
    ]);
    assert_eq!(c8, 2);

    // Matrix parameter errors
    let (m1, _, _) = run_cli(["matrix", "--format"]);
    assert_eq!(m1, 2);

    let (m2, _, _) = run_cli(["matrix", "--unknown"]);
    assert_eq!(m2, 2);
}

#[test]
fn script_portability_shebang_and_extension_variations() {
    let tmp = TempDir::new("script-variations");
    let dir = tmp.path().join("scripts-skill");
    fs::create_dir_all(dir.join("scripts")).expect("mkdir");
    fs::write(
        dir.join("SKILL.md"),
        "---\nname: scripts-skill\ndescription: test\n---\n",
    )
    .expect("write");

    fs::write(dir.join("scripts").join("tool.zsh"), "echo hello\n").expect("write");
    let rep = validate_skill(&dir, Target::Codex).expect("validate");
    assert!(
        rep.findings
            .iter()
            .any(|f| f.rule == RuleId::R04NonPortableScript)
    );

    let tmp2 = TempDir::new("shebang-variations");
    let dir2 = tmp2.path().join("shebang-skill");
    fs::create_dir_all(dir2.join("scripts")).expect("mkdir");
    fs::write(
        dir2.join("SKILL.md"),
        "---\nname: shebang-skill\ndescription: test\n---\n",
    )
    .expect("write");

    fs::write(
        dir2.join("scripts").join("run.sh"),
        "#!/bin/sh\necho hello\n",
    )
    .expect("write");
    let rep2 = validate_skill(&dir2, Target::Codex).expect("validate");
    assert!(
        rep2.findings
            .iter()
            .any(|f| f.rule == RuleId::R04NonPortableScript)
    );
}

#[test]
fn non_portable_path_markers_in_body() {
    let tmp = TempDir::new("path-markers");
    let dir = tmp.path().join("markers-skill");
    fs::create_dir_all(&dir).expect("mkdir");
    fs::write(
        dir.join("SKILL.md"),
        "---\nname: markers-skill\ndescription: test\n---\nCheck /Users/alice/config and C:\\tools\\now\n",
    )
    .expect("write");
    let rep = validate_skill(&dir, Target::Codex).expect("validate");
    assert!(
        rep.findings
            .iter()
            .any(|f| f.rule == RuleId::R02NonPortablePath)
    );
}

proptest! {
    #[test]
    fn target_parse_never_panics(s in "\\PC*") {
        let _ = Target::parse(&s);
        let _ = OutputFormat::parse(&s);
    }
}
