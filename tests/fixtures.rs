use std::fs;
use std::path::Path;

use mago_allocator::LocalArena;
use mago_database::file::FileId;
use mago_syntax::parser::parse_file_content;
use rector::project::Project;
use rector::rules;
use rector::runner::process_source;

const SEPARATOR: &str = "\n-----\n";

/// Each `tests/fixtures/<rule>/*.php.inc` holds the input, then `-----` and the
/// expected output. A fixture without `-----` must stay unchanged.
#[test]
fn fixtures() {
    let mut fixture_count = 0;
    for rule_directory in sorted_entries(Path::new("tests/fixtures")) {
        let rule_name = rule_directory.file_name().unwrap().to_string_lossy().to_string();
        let rule: Vec<_> = rules::all()
            .into_iter()
            .filter(|rule| rule.name() == rule_name)
            .collect();
        assert_eq!(rule.len(), 1, "no rule named {rule_name}");

        for fixture in sorted_entries(&rule_directory) {
            let contents = fs::read_to_string(&fixture).unwrap();
            let (input, expected) = contents.split_once(SEPARATOR).unwrap_or((&contents, &contents));
            let input = input.trim_end().to_string() + "\n";
            let expected = expected.trim_end().to_string() + "\n";

            let mut project = Project::default();
            let arena = LocalArena::new();
            project.collect(parse_file_content(&arena, FileId::zero(), input.as_bytes()));

            let (actual, _) = process_source(&fixture, &input, &rule, &project, None).unwrap();
            assert_eq!(actual, expected, "fixture {}", fixture.display());
            fixture_count += 1;
        }
    }
    assert!(fixture_count > 0);
}

fn sorted_entries(directory: &Path) -> Vec<std::path::PathBuf> {
    let mut entries: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    entries
}
