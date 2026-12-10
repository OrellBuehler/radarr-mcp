mod common;
use common::*;
use std::collections::HashSet;

#[tokio::test]
async fn registers_every_tool_group_under_unique_snake_case_names() {
    let h = setup().await;
    let names = h.registry.names();
    log_tools(&names);
    assert_eq!(names.len(), 63);
    let unique: HashSet<_> = names.iter().collect();
    assert_eq!(unique.len(), names.len());
    for name in &names {
        let mut chars = name.chars();
        assert!(chars.next().unwrap().is_ascii_lowercase(), "{name}");
        assert!(
            chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
            "{name}"
        );
    }
    for expected in [
        "list_movies",
        "add_movie",
        "get_queue",
        "run_command",
        "get_health",
    ] {
        assert!(names.contains(&expected), "{expected}");
    }
}

#[tokio::test]
async fn annotates_every_tool_with_read_only_and_destructive_hints() {
    let h = setup().await;
    const READ_PREFIXES: [&str; 7] = [
        "get_",
        "list_",
        "search_",
        "lookup_",
        "parse_",
        "test_",
        "discover_",
    ];
    for entry in h.registry.entries() {
        let ann = entry.ann.to_tool();
        let read_only = READ_PREFIXES.iter().any(|p| entry.name.starts_with(p));
        assert_eq!(ann.read_only_hint, Some(read_only), "{}", entry.name);
        if !read_only {
            assert!(ann.destructive_hint.is_some(), "{}", entry.name);
            assert!(ann.idempotent_hint.is_some(), "{}", entry.name);
        }
    }
    for name in [
        "delete_movie",
        "delete_movies",
        "delete_movie_files",
        "remove_queue_items",
        "remove_blocklist_items",
        "remove_exclusions",
        "delete_tag",
        "mark_history_failed",
        "run_command",
    ] {
        let entry = h.registry.entry(name).unwrap();
        assert_eq!(entry.ann.to_tool().destructive_hint, Some(true), "{name}");
    }
}
