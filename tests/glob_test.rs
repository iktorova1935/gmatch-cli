use std::path::Path;

use gmatch::glob::{expand, GlobError, Matcher, Pattern};

#[test]
fn star_stays_inside_a_segment() {
    let pattern = Pattern::new("*.rs").unwrap();
    assert!(pattern.matches("main.rs"));
    assert!(!pattern.matches("src/main.rs"));
}

#[test]
fn double_star_spans_directories() {
    let pattern = Pattern::new("src/**/*.rs").unwrap();
    assert!(pattern.matches("src/main.rs"));
    assert!(pattern.matches("src/a/b/c.rs"));
    assert!(!pattern.matches("tests/main.rs"));
}

#[test]
fn question_mark_takes_one_char() {
    let pattern = Pattern::new("a?c").unwrap();
    assert!(pattern.matches("abc"));
    assert!(!pattern.matches("ac"));
    assert!(!pattern.matches("abbc"));
}

#[test]
fn classes_and_negation() {
    assert!(Pattern::new("v[0-9].txt").unwrap().matches("v7.txt"));
    assert!(!Pattern::new("v[0-9].txt").unwrap().matches("vx.txt"));
    assert!(Pattern::new("v[!0-9].txt").unwrap().matches("vx.txt"));
}

#[test]
fn escapes_are_literal() {
    let pattern = Pattern::new(r"a\*b").unwrap();
    assert!(pattern.matches("a*b"));
    assert!(!pattern.matches("axb"));
}

#[test]
fn braces_expand_to_alternatives() {
    assert_eq!(expand("*.{rs,toml}").unwrap(), vec!["*.rs", "*.toml"]);
}

#[test]
fn nested_braces_expand_in_order() {
    assert_eq!(expand("a{b,c{d,e}}f").unwrap(), vec!["abf", "acdf", "acef"]);
}

#[test]
fn unclosed_brace_reports_offset() {
    assert_eq!(expand("src/{a,b").unwrap_err(), GlobError::UnclosedBrace(4));
}

#[test]
fn matcher_counts_expanded_patterns() {
    let matcher = Matcher::new(&["*.{rs,md}".to_string()], Path::new(".")).unwrap();
    assert_eq!(matcher.patterns(), 2);
    assert!(matcher.matches("README.md"));
    assert!(!matcher.matches("README.txt"));
}
