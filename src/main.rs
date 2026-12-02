use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use rector::php_version::PhpVersion;
use rector::rule::Rule;
use rector::{rules, runner};
use similar::TextDiff;

#[derive(Parser)]
#[command(name = "rector", about = "Rector in Rust - fixes PHP code")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Apply rules to PHP files
    Run {
        /// Comma-separated rule names; all rules when omitted
        #[arg(long, value_delimiter = ',')]
        rule: Vec<String>,
        /// Report changes without writing them
        #[arg(long)]
        dry_run: bool,
        /// Target PHP version, e.g. 8.1; read from composer.json when omitted
        #[arg(long)]
        php_version: Option<String>,
        #[arg(required = true)]
        paths: Vec<PathBuf>,
    },
    /// List available rules
    ListRules,
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::ListRules => {
            for rule in rules::all() {
                println!("{}", rule.name());
            }
            ExitCode::SUCCESS
        }
        Command::Run {
            rule,
            dry_run,
            php_version,
            paths,
        } => run(&rule, dry_run, php_version.as_deref(), &paths),
    }
}

fn run(rule_names: &[String], dry_run: bool, php_version: Option<&str>, paths: &[PathBuf]) -> ExitCode {
    let selected_rules = match select_rules(rule_names) {
        Ok(selected_rules) => selected_rules,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };

    let php_version = match php_version {
        Some(constraint) => PhpVersion::parse(constraint),
        None => PhpVersion::from_composer_json(&PathBuf::from("composer.json")),
    };
    match php_version {
        Some(version) => println!(" PHP {version}"),
        None => println!(" PHP version unknown, every rule runs"),
    }

    let files = runner::find_php_files(paths);
    let outcome = runner::run(&files, &selected_rules, php_version);

    for failure in &outcome.failures {
        eprintln!(
            " [WARNING] {} could not be parsed, skipped: {}",
            failure.path.display(),
            failure.message
        );
    }

    let mut applied_rules: Vec<&str> = Vec::new();
    for (index, change) in outcome.changes.iter().enumerate() {
        println!("\n{}) {}\n", index + 1, change.path.display());
        let diff = TextDiff::from_lines(&change.original, &change.changed);
        print!("{}", diff.unified_diff().context_radius(3));
        applied_rules.extend(&change.applied_rules);

        if !dry_run && let Err(error) = std::fs::write(&change.path, &change.changed) {
            eprintln!(" [ERROR] {}: {error}", change.path.display());
            return ExitCode::FAILURE;
        }
    }

    applied_rules.sort();
    applied_rules.dedup();
    if !applied_rules.is_empty() {
        println!("\nApplied rules:");
        for name in applied_rules {
            println!(" * {name}");
        }
    }

    let verb = if dry_run {
        "would have been changed (dry-run)"
    } else {
        "changed"
    };
    println!("\n [OK] {} of {} files {verb}", outcome.changes.len(), files.len());
    ExitCode::SUCCESS
}

fn select_rules(names: &[String]) -> Result<Vec<Box<dyn Rule>>, String> {
    let all = rules::all();
    if names.is_empty() {
        return Ok(all);
    }
    for name in names {
        if !all.iter().any(|rule| rule.name() == name) {
            return Err(format!("Unknown rule \"{name}\", see `rector list-rules`"));
        }
    }
    Ok(all
        .into_iter()
        .filter(|rule| names.iter().any(|name| name == rule.name()))
        .collect())
}
