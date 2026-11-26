use std::collections::{HashMap, HashSet};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{Args as ClapArgs, ValueEnum};

pub mod finding;
pub mod rules;

use finding::{DEFAULT_RULES, Rule};

/// Line length checked by the line-length rule when it is enabled.
const DEFAULT_LINE_LENGTH: usize = 100;
/// Directories never walked when an argument is a directory.
const SKIPPED_DIRS: [&str; 3] = [".git", "target", "node_modules"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, ValueEnum)]
enum Format {
    #[default]
    Text,
    Json,
}

/// Options of `dkt lint`.
#[derive(ClapArgs, Debug)]
pub struct Args {
    /// Markdown files or directories to check; reads stdin when omitted, or for "-".
    paths: Vec<PathBuf>,

    /// Turn a rule off; repeat for several.
    #[arg(long, value_enum, value_name = "RULE")]
    disable: Vec<Rule>,

    /// Turn on a rule that is off by default; repeat for several.
    #[arg(long, value_enum, value_name = "RULE")]
    enable: Vec<Rule>,

    /// Maximum line length for the line-length rule.
    #[arg(long, default_value_t = DEFAULT_LINE_LENGTH, value_name = "N")]
    line_length: usize,

    /// Output format.
    #[arg(long, value_enum, default_value_t)]
    format: Format,

    /// List the rules with their default state and exit.
    #[arg(long)]
    list_rules: bool,
}

/// Markdown files under `path`, or the path itself when it is a file.
fn collect(path: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    if !path.is_dir() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(path)
        .with_context(|| format!("cannot read {}", path.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    entries.sort();
    for entry in entries {
        let name = entry.file_name().unwrap_or_default().to_string_lossy();
        if entry.is_dir() {
            if !name.starts_with('.') && !SKIPPED_DIRS.contains(&name.as_ref()) {
                collect(&entry, out)?;
            }
        } else if entry
            .extension()
            .is_some_and(|e| e == "md" || e == "markdown")
        {
            out.push(entry);
        }
    }
    Ok(())
}

fn read_input(path: &Path) -> Result<String> {
    if path.as_os_str() == "-" {
        let mut text = String::new();
        io::stdin()
            .read_to_string(&mut text)
            .context("cannot read stdin")?;
        return Ok(text);
    }
    std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))
}

/// The documents that lack a twin in a language that twins of the checked files are written in, each with the reason.
fn untranslated(files: &[PathBuf]) -> Vec<(PathBuf, String)> {
    let codes: std::collections::BTreeSet<String> = files
        .iter()
        .filter_map(|p| crate::site::lang::twin_code(p))
        .collect();
    let mut out = Vec::new();
    for path in files
        .iter()
        .filter(|p| p.as_os_str() != "-" && crate::site::lang::twin_code(p).is_none())
    {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some((stem, ext)) = name.rsplit_once('.') else {
            continue;
        };
        for code in &codes {
            let twin = format!("{stem}.{code}.{ext}");
            if !path.with_file_name(&twin).is_file() {
                out.push((
                    path.clone(),
                    format!("no translation in {code}: {twin} does not exist"),
                ));
            }
        }
    }
    out
}

/// What the properties file of a document sets for its check.
struct Setting {
    /// The rules on: the defaults, then `[lint]` of the file, then the command line.
    enabled: HashSet<Rule>,
    /// The days after which a dated page is stale, none when `[lint]` does not set them.
    stale_after: Option<u32>,
    /// The conditions that the properties file declares, none without the file.
    declared: Option<crate::conditions::Declared>,
}

/// The rule of a name of `[lint]`, none for the check of a site that `dkt lint` does not run.
fn rule_of(name: &str, config: &Path) -> Result<Option<Rule>> {
    if name == crate::site::UNSERVED {
        return Ok(None);
    }
    Rule::from_str(name, true)
        .map(Some)
        .map_err(|_| anyhow::anyhow!("{}: unknown lint rule '{name}' in [lint]", config.display()))
}

/// Writes a finding of `rule` on line 1 of `name`.
fn write_finding(
    out: &mut impl Write,
    cli: &Args,
    name: &str,
    rule: Rule,
    message: String,
) -> Result<()> {
    let finding = finding::Finding {
        line: 1,
        column: 1,
        rule,
        message,
    };
    match cli.format {
        Format::Text => writeln!(out, "{}", finding.render(name))?,
        Format::Json => writeln!(out, "{}", finding.render_json(name))?,
    }
    Ok(())
}

/// The setting of the properties file `config`, none for a document without one.
/// Declarations of conditions that do not hold are a finding on the file.
fn setting_of(
    out: &mut impl Write,
    cli: &Args,
    config: Option<&Path>,
    findings: &mut usize,
) -> Result<Setting> {
    let project = match config {
        Some(config) => crate::project::read(config)?,
        None => crate::project::Project::default(),
    };
    let mut enabled: HashSet<Rule> = DEFAULT_RULES.into_iter().collect();
    let mut disabled: HashSet<Rule> = HashSet::new();
    if let Some(config) = config {
        for name in &project.lint.enable {
            enabled.extend(rule_of(name, config)?);
        }
        for name in &project.lint.disable {
            if let Some(rule) = rule_of(name, config)? {
                enabled.remove(&rule);
                disabled.insert(rule);
            }
        }
    }
    enabled.extend(cli.enable.iter().copied());
    for rule in &cli.disable {
        enabled.remove(rule);
        disabled.insert(*rule);
    }
    let stale_after = project
        .lint
        .stale_after
        .filter(|_| !disabled.contains(&Rule::PageStale));
    let mut declared = None;
    if let Some(config) = config.filter(|_| enabled.contains(&Rule::SiteAnnotation))
        && let Ok((cfg, _)) = crate::site::read_config(config, &[])
    {
        match crate::conditions::Declared::from_config(&cfg) {
            Ok(found) => declared = Some(found),
            Err(why) => {
                *findings += 1;
                let name = config.display().to_string();
                write_finding(
                    out,
                    cli,
                    &name,
                    Rule::SiteAnnotation,
                    format!("condition: {why}"),
                )?;
            }
        }
    }
    Ok(Setting {
        enabled,
        stale_after,
        declared,
    })
}

/// Returns the number of findings and the number of files that could not be read.
fn check_files(cli: &Args) -> Result<(usize, usize)> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    if cli.list_rules {
        for rule in Rule::value_variants() {
            let state = if rule.on_by_default() { "on" } else { "off" };
            writeln!(out, "{rule}\t{state}")?;
        }
        out.flush()?;
        return Ok((0, 0));
    }
    let mut files = Vec::new();
    if cli.paths.is_empty() {
        files.push(PathBuf::from("-"));
    } else {
        for path in &cli.paths {
            collect(path, &mut files)?;
        }
    }
    let mut findings = 0;
    let mut failures = 0;
    // The setting of each properties file, read once, and the properties file of each document.
    let mut settings: HashMap<Option<PathBuf>, Setting> = HashMap::new();
    let mut config_of: HashMap<PathBuf, Option<PathBuf>> = HashMap::new();
    for path in &files {
        let config = crate::project::properties_of(Some(path))?;
        if !settings.contains_key(&config) {
            let setting = setting_of(&mut out, cli, config.as_deref(), &mut findings)?;
            settings.insert(config.clone(), setting);
        }
        config_of.insert(path.clone(), config);
    }
    let setting = |path: &Path| -> &Setting {
        let config = config_of.get(path).cloned().flatten();
        &settings[&config]
    };
    for (path, line) in untranslated(&files) {
        if setting(&path).enabled.contains(&Rule::I18nMissing) {
            findings += 1;
            write_finding(
                &mut out,
                cli,
                &path.display().to_string(),
                Rule::I18nMissing,
                line,
            )?;
        }
    }
    let narration = settings.values().any(|s| {
        finding::NARRATION_RULES
            .iter()
            .any(|r| s.enabled.contains(r))
    });
    if narration {
        for (path, rule, message) in crate::narration::clips::lint(&files) {
            if setting(&path).enabled.contains(&rule) {
                findings += 1;
                write_finding(&mut out, cli, &path.display().to_string(), rule, message)?;
            }
        }
    }
    let today = crate::date::today();
    for path in &files {
        let text = match read_input(path) {
            Ok(text) => text,
            Err(e) => {
                eprintln!("dkt lint: {e:#}");
                failures += 1;
                continue;
            }
        };
        let name = path.display().to_string();
        let setting = setting(path);
        let mut found = rules::check(path, &text, &setting.enabled, cli.line_length);
        // Every name of every document is checked against the declared conditions, whatever the render.
        if let Some(declared) = setting
            .declared
            .as_ref()
            .filter(|_| setting.enabled.contains(&Rule::SiteAnnotation))
        {
            let src = rules::Source::new(path, &text);
            let mut names = Vec::new();
            rules::check_conditions(&src, Some(declared), &mut names);
            found.extend(
                names
                    .into_iter()
                    .filter(|f| f.message.contains("is not declared")),
            );
        }
        if let Some(days) = setting.stale_after {
            found.extend(
                crate::site::fresh::stale(&text, i64::from(days), today)
                    .into_iter()
                    .map(|(line, why)| finding::Finding {
                        line,
                        column: 1,
                        rule: Rule::PageStale,
                        message: why,
                    }),
            );
        }
        for finding in found {
            findings += 1;
            match cli.format {
                Format::Text => writeln!(out, "{}", finding.render(&name))?,
                Format::Json => writeln!(out, "{}", finding.render_json(&name))?,
            }
        }
    }
    out.flush()?;
    Ok((findings, failures))
}

/// Runs `dkt lint`; the exit code is a failure when a rule fired or a file could not be read.
pub fn run(args: &Args) -> Result<ExitCode> {
    Ok(match check_files(args)? {
        (0, 0) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    })
}
