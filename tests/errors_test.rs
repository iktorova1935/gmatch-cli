use gmatch::glob::{expand, GlobError, Pattern};

#[test]
fn unclosed_bracket_reports_offset() {
    assert_eq!(Pattern::new("src/[abc").unwrap_err(), GlobError::UnclosedBracket(0));
}

#[test]
fn dangling_escape_is_rejected() {
    assert_eq!(Pattern::new("src/a\\").unwrap_err(), GlobError::InvalidEscape(1));
}

#[test]
fn empty_pattern_is_rejected() {
    assert_eq!(Pattern::new("").unwrap_err(), GlobError::Empty);
}

#[test]
fn deep_braces_stop_at_limit() {
    let mut pattern = String::new();
    for _ in 0..10 {
        pattern.push_str("{a,");
    }
    pattern.push('z');
    for _ in 0..10 {
        pattern.push('}');
    }
    assert_eq!(expand(&pattern).unwrap_err(), GlobError::TooDeep);
}
