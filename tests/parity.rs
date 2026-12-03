//! Runs the rector-src test fixtures of every Rector rule in parity/ported.txt
//! through the rules ported from it, and checks each fixture's outcome against
//! the parity/rector-fixtures.txt snapshot.
//!
//! RECTOR_SRC=<rector-src checkout> cargo test --test parity
//! Add UPDATE_SNAPSHOT=1 to rewrite the snapshot, and RECO_SNAPSHOT=<reco's
//! parity/rector-fixtures.txt> to list the fixtures where reco does better.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use mago_allocator::LocalArena;
use mago_database::file::FileId;
use mago_syntax::parser::parse_file_content;
use rayon::prelude::*;
use rector::project::Project;
use rector::rule::Rule;
use rector::rules;
use rector::runner::process_source;

const PORTED: &str = "parity/ported.txt";
const SNAPSHOT: &str = "parity/rector-fixtures.txt";
const SNAPSHOT_HEADER: &str = "# status of every rector-src fixture of the Rector rules in parity/ported.txt\n\
# regenerate with: RECTOR_SRC=... UPDATE_SNAPSHOT=1 cargo test --test parity\n";

// Ordered from best to worst, so a reco comparison can tell which side does better.
const STATUSES: [&str; 7] = ["match", "skip", "format", "declined", "diverge", "overreach", "error"];

struct Fixture {
    /// Relative to the rector-src root, the key reco's snapshot uses too.
    path: String,
    absolute_path: PathBuf,
    rule_names: Vec<String>,
    source_directory: Option<PathBuf>,
}

#[test]
fn rector_fixtures_parity() {
    let Ok(rector_src) = std::env::var("RECTOR_SRC") else {
        eprintln!("set RECTOR_SRC to a rector-src checkout to run the parity check");
        return;
    };
    let rector_src = PathBuf::from(rector_src);

    let fixtures = collect_fixtures(&rector_src);
    assert!(
        !fixtures.is_empty(),
        "no fixtures found, is RECTOR_SRC a rector-src checkout?"
    );

    let statuses: BTreeMap<String, &str> = fixtures
        .par_iter()
        .map(|fixture| (fixture.path.clone(), classify(fixture)))
        .collect();

    print_counts(&statuses);
    if let Ok(reco_snapshot) = std::env::var("RECO_SNAPSHOT") {
        compare_with_reco(&statuses, &read_snapshot(&fs::read_to_string(reco_snapshot).unwrap()));
    }

    let rendered: String = statuses
        .iter()
        .map(|(path, status)| format!("{status} {path}\n"))
        .collect();
    if std::env::var("UPDATE_SNAPSHOT").is_ok() {
        fs::write(SNAPSHOT, format!("{SNAPSHOT_HEADER}{rendered}")).unwrap();
        return;
    }

    let expected = read_snapshot(&fs::read_to_string(SNAPSHOT).unwrap_or_default());
    let mut errors = Vec::new();
    for (path, status) in &statuses {
        match expected.get(path) {
            None => errors.push(format!("{path}: new fixture, now {status}")),
            Some(previous) if previous != status => errors.push(format!("{path}: was {previous}, now {status}")),
            _ => {}
        }
    }
    for (path, status) in &expected {
        if !statuses.contains_key(path) {
            errors.push(format!("{path}: listed as {status} but no longer a fixture"));
        }
    }
    assert!(
        errors.is_empty(),
        "{}\nif intended, regenerate the snapshot with UPDATE_SNAPSHOT=1",
        errors.join("\n")
    );
}

fn collect_fixtures(rector_src: &Path) -> Vec<Fixture> {
    let mut rule_names_by_class: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in fs::read_to_string(PORTED).unwrap().lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let (rule_name, classes) = line.split_once(' ').unwrap();
        for class in classes.split(',') {
            rule_names_by_class
                .entry(class.to_string())
                .or_default()
                .push(rule_name.to_string());
        }
    }

    let mut fixtures = Vec::new();
    for (class, rule_names) in rule_names_by_class {
        let relative = class.strip_prefix("Rector\\").unwrap().replace('\\', "/");
        let test_directory = rector_src.join("rules-tests").join(relative);
        assert!(test_directory.is_dir(), "{class}: no {}", test_directory.display());

        let source_directory = Some(test_directory.join("Source")).filter(|directory| directory.is_dir());
        for fixture_directory in fixture_directories(&test_directory) {
            for entry in walkdir::WalkDir::new(fixture_directory).sort_by_file_name() {
                let entry = entry.unwrap();
                if !entry.file_name().to_string_lossy().ends_with(".php.inc") {
                    continue;
                }
                fixtures.push(Fixture {
                    path: entry
                        .path()
                        .strip_prefix(rector_src)
                        .unwrap()
                        .to_string_lossy()
                        .to_string(),
                    absolute_path: entry.path().to_path_buf(),
                    rule_names: rule_names.clone(),
                    source_directory: source_directory.clone(),
                });
            }
        }
    }
    fixtures
}

/// The directories each `*Test.php` yields fixtures from.
fn fixture_directories(test_directory: &Path) -> Vec<PathBuf> {
    const MARKER: &str = "yieldFilesFromDirectory(__DIR__ . '/";

    let mut directories = Vec::new();
    for entry in fs::read_dir(test_directory).unwrap() {
        let path = entry.unwrap().path();
        if !path.to_string_lossy().ends_with("Test.php") {
            continue;
        }
        let contents = fs::read_to_string(&path).unwrap();
        for (index, _) in contents.match_indices(MARKER) {
            let rest = &contents[index + MARKER.len()..];
            let directory = &rest[..rest.find('\'').unwrap()];
            directories.push(test_directory.join(directory));
        }
    }
    directories.sort();
    directories.dedup();
    directories
}

fn classify(fixture: &Fixture) -> &'static str {
    let contents = fs::read_to_string(&fixture.absolute_path).unwrap();
    let (input, expected) = split_fixture(&contents);
    let rector_changes = expected.is_some();
    let expected = expected.unwrap_or_else(|| input.clone());

    let selected: Vec<Box<dyn Rule>> = rules::all()
        .into_iter()
        .filter(|rule| fixture.rule_names.iter().any(|name| name == rule.name()))
        .collect();

    let mut project = Project::default();
    for source in project_sources(fixture, &input) {
        let arena = LocalArena::new();
        let program = parse_file_content(&arena, FileId::zero(), source.as_bytes());
        if program.errors.is_empty() {
            project.collect(program);
        }
    }

    let Ok((actual, _)) = process_source(&fixture.absolute_path, &input, &selected, &project, None) else {
        return "error";
    };
    let changed = actual != input;

    match (rector_changes, changed) {
        (false, false) => "skip",
        (false, true) => "overreach",
        (true, false) => "declined",
        (true, true) if actual == expected => "match",
        (true, true) if without_whitespace(&actual) == without_whitespace(&expected) => "format",
        (true, true) => "diverge",
    }
}

/// The fixture input plus the `Source/` classes of its test, which are read
/// for project facts but never rewritten.
fn project_sources(fixture: &Fixture, input: &str) -> Vec<String> {
    let mut sources = vec![input.to_string()];
    if let Some(directory) = &fixture.source_directory {
        for entry in walkdir::WalkDir::new(directory)
            .sort_by_file_name()
            .into_iter()
            .flatten()
        {
            if entry.path().extension().is_some_and(|extension| extension == "php") {
                sources.push(fs::read_to_string(entry.path()).unwrap());
            }
        }
    }
    sources
}

/// Splits on a `-----` line; without one, Rector leaves the input as it is.
fn split_fixture(contents: &str) -> (String, Option<String>) {
    let normalize = |part: &str| part.trim_end().to_string() + "\n";
    let mut input = Vec::new();
    let mut lines = contents.lines();
    for line in lines.by_ref() {
        if line == "-----" {
            let expected: Vec<&str> = lines.collect();
            return (normalize(&input.join("\n")), Some(normalize(&expected.join("\n"))));
        }
        input.push(line);
    }
    (normalize(contents), None)
}

fn without_whitespace(code: &str) -> String {
    code.chars().filter(|character| !character.is_whitespace()).collect()
}

fn read_snapshot(contents: &str) -> BTreeMap<String, String> {
    contents
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .filter_map(|line| line.split_once(' '))
        .map(|(status, path)| (path.to_string(), status.to_string()))
        .collect()
}

fn print_counts(statuses: &BTreeMap<String, &str>) {
    let counts: Vec<String> = STATUSES
        .iter()
        .map(|status| {
            format!(
                "{} {status}",
                statuses.values().filter(|value| *value == status).count()
            )
        })
        .collect();
    eprintln!("{} fixtures: {}", statuses.len(), counts.join(", "));
}

fn compare_with_reco(statuses: &BTreeMap<String, &str>, reco: &BTreeMap<String, String>) {
    let rank = |status: &str| {
        STATUSES
            .iter()
            .position(|known| *known == status)
            .unwrap_or(STATUSES.len())
    };
    let mut behind = 0;
    for (path, status) in statuses {
        let Some(reco_status) = reco.get(path) else {
            continue;
        };
        if rank(reco_status) < rank(status) {
            eprintln!("behind reco: {path}: reco {reco_status}, here {status}");
            behind += 1;
        }
    }
    eprintln!("{behind} fixtures behind reco");
}
