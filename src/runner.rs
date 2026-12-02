use std::path::{Path, PathBuf};

use mago_allocator::LocalArena;
use mago_database::file::FileId;
use mago_syntax::parser::parse_file_content;
use rayon::prelude::*;

use crate::edit::apply_edits;
use crate::php_version::PhpVersion;
use crate::project::Project;
use crate::rule::{Context, Rule};

const SKIPPED_DIRECTORIES: [&str; 5] = ["vendor", "node_modules", "var", ".git", ".idea"];

pub struct FileChange {
    pub path: PathBuf,
    pub original: String,
    pub changed: String,
    pub applied_rules: Vec<&'static str>,
}

pub struct ParseFailure {
    pub path: PathBuf,
    pub message: String,
}

pub struct Outcome {
    pub changes: Vec<FileChange>,
    pub failures: Vec<ParseFailure>,
}

/// Every `*.php` file under the paths, sorted so output is deterministic.
pub fn find_php_files(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = paths
        .iter()
        .flat_map(|path| {
            walkdir::WalkDir::new(path)
                .into_iter()
                .filter_entry(|entry| {
                    entry.depth() == 0 || !SKIPPED_DIRECTORIES.contains(&entry.file_name().to_string_lossy().as_ref())
                })
                .filter_map(Result::ok)
                .filter(|entry| entry.file_type().is_file() && entry.path().extension().is_some_and(|ext| ext == "php"))
                .map(|entry| entry.into_path())
        })
        .collect();
    files.sort();
    files.dedup();
    files
}

/// Runs in two parallel passes: the first collects project-wide facts, the
/// second applies rules to each file against them.
pub fn run(files: &[PathBuf], rules: &[Box<dyn Rule>], php_version: Option<PhpVersion>) -> Outcome {
    let sources: Vec<(PathBuf, String)> = files
        .par_iter()
        .filter_map(|path| std::fs::read_to_string(path).ok().map(|source| (path.clone(), source)))
        .collect();

    let project = sources
        .par_iter()
        .map(|(path, source)| {
            let mut project = Project::default();
            let arena = LocalArena::new();
            let program = parse_file_content(&arena, file_id(path), source.as_bytes());
            if program.errors.is_empty() {
                project.collect(program);
            }
            project
        })
        .reduce(Project::default, Project::merge);

    let results: Vec<Result<Option<FileChange>, ParseFailure>> = sources
        .into_par_iter()
        .map(|(path, source)| process(path, source, rules, &project, php_version))
        .collect();

    let mut outcome = Outcome {
        changes: Vec::new(),
        failures: Vec::new(),
    };
    for result in results {
        match result {
            Ok(Some(change)) => outcome.changes.push(change),
            Ok(None) => {}
            Err(failure) => outcome.failures.push(failure),
        }
    }
    outcome
}

/// Applies rules to one source, each on a fresh parse of the previous rule's output.
pub fn process_source(
    path: &Path,
    source: &str,
    rules: &[Box<dyn Rule>],
    project: &Project,
    php_version: Option<PhpVersion>,
) -> Result<(String, Vec<&'static str>), String> {
    let mut current = source.to_string();
    let mut applied_rules = Vec::new();

    for rule in rules {
        let arena = LocalArena::new();
        let program = parse_file_content(&arena, file_id(path), current.as_bytes());
        if let Some(error) = program.errors.first() {
            return Err(format!("{error:?}"));
        }

        let context = Context {
            source: &current,
            project,
            php_version,
        };
        let edits = rule.apply(program, &context);
        if edits.is_empty() {
            continue;
        }
        let changed = apply_edits(&current, edits);
        if changed != current {
            applied_rules.push(rule.name());
            current = changed;
        }
    }

    Ok((current, applied_rules))
}

fn process(
    path: PathBuf,
    source: String,
    rules: &[Box<dyn Rule>],
    project: &Project,
    php_version: Option<PhpVersion>,
) -> Result<Option<FileChange>, ParseFailure> {
    match process_source(&path, &source, rules, project, php_version) {
        Ok((_, applied_rules)) if applied_rules.is_empty() => Ok(None),
        Ok((changed, applied_rules)) => Ok(Some(FileChange {
            path,
            original: source,
            changed,
            applied_rules,
        })),
        Err(message) => Err(ParseFailure { path, message }),
    }
}

fn file_id(path: &Path) -> FileId {
    FileId::new(path.to_string_lossy().as_bytes())
}
