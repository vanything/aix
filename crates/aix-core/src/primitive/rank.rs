use super::response::SearchMatch;
use super::search::Ranker;

const DEFINITION_PREFIXES: &[&str] = &[
    "fn ",
    "func ",
    "def ",
    "class ",
    "struct ",
    "enum ",
    "trait ",
    "interface ",
    "impl ",
    "type ",
    "async ",
    "pub ",
    "export ",
    "function ",
    "static ",
    "const ",
];
const TEST_DIRECTORIES: &[&str] = &["tests", "test", "__tests__", "spec"];
const TEST_FILE_MARKERS: &[&str] = &[".test.", ".spec.", "_test.", "_tests."];
const AUXILIARY_DIRECTORIES: &[&str] = &["examples", "benches", "docs"];

pub struct RelevanceRanker;

impl Ranker for RelevanceRanker {
    fn rank(&self, matches: &mut Vec<SearchMatch>, limit: usize) {
        for item in matches.iter_mut() {
            item.score = score(item);
        }
        if matches.len() <= limit {
            return;
        }
        matches.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.path.cmp(&b.path))
                .then_with(|| a.line.cmp(&b.line))
        });
        matches.truncate(limit);
    }
}

fn score(item: &SearchMatch) -> i32 {
    let mut score = 10;
    let line = item.preview.trim_start();
    if DEFINITION_PREFIXES
        .iter()
        .any(|prefix| line.starts_with(prefix))
    {
        score += 8;
    }

    let path = item
        .path
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let mut components = path.split('/');
    let name = components.next_back().unwrap_or(&path);
    let directories: Vec<&str> = components.collect();
    let is_test = directories.iter().any(|dir| TEST_DIRECTORIES.contains(dir))
        || TEST_FILE_MARKERS.iter().any(|marker| name.contains(marker))
        || name.starts_with("test_");
    if is_test {
        score -= 4;
    }
    if directories
        .iter()
        .any(|dir| AUXILIARY_DIRECTORIES.contains(dir))
    {
        score -= 2;
    }

    score -= directories.len().saturating_sub(2).min(3) as i32;
    score
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(path: &str, line: usize, preview: &str) -> SearchMatch {
        SearchMatch {
            path: path.into(),
            line,
            column: 1,
            preview: preview.to_string(),
            before: Vec::new(),
            after: Vec::new(),
            score: 0,
        }
    }

    fn paths(matches: &[SearchMatch]) -> Vec<String> {
        matches
            .iter()
            .map(|item| format!("{}:{}", item.path.display(), item.line))
            .collect()
    }

    #[test]
    fn keeps_path_order_when_everything_fits() {
        let mut matches = vec![item("b.rs", 1, "usage"), item("a.rs", 9, "usage")];
        RelevanceRanker.rank(&mut matches, 10);
        assert_eq!(paths(&matches), ["b.rs:1", "a.rs:9"]);
        assert!(matches.iter().all(|item| item.score != 0));
    }

    #[test]
    fn ranks_definitions_above_usages_when_truncating() {
        let mut matches = vec![
            item("src/a/b/c/d/deep.rs", 40, "let x = foo();"),
            item("src/tests/foo_test.rs", 3, "assert foo()"),
            item("src/foo.rs", 12, "pub fn foo() {}"),
        ];
        RelevanceRanker.rank(&mut matches, 2);
        assert_eq!(paths(&matches), ["src/foo.rs:12", "src/a/b/c/d/deep.rs:40"]);
    }

    #[test]
    fn truncates_to_the_limit() {
        let mut matches: Vec<SearchMatch> = (0..25)
            .map(|index| item("src/a.rs", index + 1, "usage"))
            .collect();
        RelevanceRanker.rank(&mut matches, 10);
        assert_eq!(matches.len(), 10);
        assert_eq!(matches[0].line, 1);
        assert_eq!(matches[9].line, 10);
    }

    #[test]
    fn ranking_is_deterministic_for_shuffled_input() {
        let build = |order: &[usize]| -> Vec<SearchMatch> {
            order
                .iter()
                .map(|index| {
                    item(
                        "src/lib.rs",
                        index + 1,
                        if *index == 7 { "fn foo() {}" } else { "usage" },
                    )
                })
                .collect()
        };
        let mut first = build(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        let mut second = build(&[9, 3, 7, 1, 8, 0, 5, 2, 6, 4]);
        RelevanceRanker.rank(&mut first, 3);
        RelevanceRanker.rank(&mut second, 3);
        assert_eq!(paths(&first), paths(&second));
        assert_eq!(first[0].line, 8);
    }

    #[test]
    fn scores_test_and_nested_paths_lower() {
        let definition = item("src/foo.rs", 1, "fn foo() {}");
        let usage = item("src/foo.rs", 2, "foo();");
        let test = item("src/tests/foo.rs", 3, "foo();");
        assert!(score(&definition) > score(&usage));
        assert!(score(&usage) > score(&test));
        assert!(score(&item("a/b.rs", 1, "x")) > score(&item("a/b/c/d/e/f.rs", 1, "x")));
    }
}
