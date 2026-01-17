//! Command fallback for low-confidence entity searches.
//!
//! When entity search results have low confidence, inject matching commands
//! as suggestions to provide more options.

use std::collections::HashMap;

use crate::commands::LauncherCommand;
use crate::search::SearchResult;

/// Threshold below which we consider injecting command suggestions.
const LOW_CONFIDENCE_THRESHOLD: f64 = 0.4;

/// Maximum number of commands to inject.
const MAX_COMMANDS_TO_INJECT: usize = 2;

/// Inject matching commands when entity results have low confidence.
///
/// If the best entity result scores below the threshold, adds matching commands
/// as suggestions to give users more options.
pub fn maybe_inject_commands(
    results: &mut Vec<SearchResult>,
    commands: &[LauncherCommand],
    query: &str,
) {
    let best_score = results.first().map(|r| r.score).unwrap_or(0.0);

    if best_score >= LOW_CONFIDENCE_THRESHOLD {
        return;
    }

    let query_lower = query.to_lowercase();
    let mut matching_commands: Vec<_> = commands
        .iter()
        .filter(|cmd| command_matches(cmd, &query_lower))
        .map(|cmd| (cmd, command_match_score(cmd, &query_lower)))
        .collect();

    matching_commands.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    for (cmd, score) in matching_commands.into_iter().take(MAX_COMMANDS_TO_INJECT) {
        results.push(SearchResult {
            id: cmd.id.clone(),
            entity_type: "command".to_string(),
            title: cmd.label.clone(),
            subtitle: Some(cmd.description.clone()),
            icon: "terminal".to_string(),
            href: cmd.href.clone(),
            score: score * 0.5,
            match_reason: Some("command".to_string()),
            deep_paths: vec![],
            context_hint: None,
            metadata: HashMap::new(),
        });
    }
}

fn command_matches(cmd: &LauncherCommand, query: &str) -> bool {
    let label_lower = cmd.label.to_lowercase();
    let desc_lower = cmd.description.to_lowercase();

    label_lower.contains(query)
        || desc_lower.contains(query)
        || cmd
            .keywords
            .iter()
            .any(|k| k.to_lowercase().contains(query))
        || query.split_whitespace().all(|word| {
            label_lower.contains(word)
                || desc_lower.contains(word)
                || cmd.keywords.iter().any(|k| k.to_lowercase().contains(word))
        })
}

fn command_match_score(cmd: &LauncherCommand, query: &str) -> f64 {
    let label_lower = cmd.label.to_lowercase();

    if label_lower == query {
        return 1.0;
    }
    if label_lower.starts_with(query) {
        return 0.9;
    }
    if label_lower.contains(query) {
        return 0.7;
    }
    if cmd.keywords.iter().any(|k| k.to_lowercase() == query) {
        return 0.8;
    }
    if cmd
        .keywords
        .iter()
        .any(|k| k.to_lowercase().contains(query))
    {
        return 0.6;
    }

    0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_command() -> LauncherCommand {
        LauncherCommand {
            id: "test.create-pass".to_string(),
            label: "Create Guest Pass".to_string(),
            description: "Issue a new guest pass".to_string(),
            icon: "ticket".to_string(),
            shortcut: None,
            href: "/parking/guest-passes/new".to_string(),
            category: Some("parking".to_string()),
            required_permissions: vec!["parking.passes.create".to_string()],
            keywords: vec![
                "guest".to_string(),
                "visitor".to_string(),
                "pass".to_string(),
            ],
            params: vec![],
            is_contextual: false,
            is_destructive: false,
            score: 0.0,
        }
    }

    #[test]
    fn test_command_matches_label() {
        let cmd = test_command();
        assert!(command_matches(&cmd, "guest"));
        assert!(command_matches(&cmd, "create"));
        assert!(command_matches(&cmd, "pass"));
    }

    #[test]
    fn test_command_matches_keyword() {
        let cmd = test_command();
        assert!(command_matches(&cmd, "visitor"));
    }

    #[test]
    fn test_command_no_match() {
        let cmd = test_command();
        assert!(!command_matches(&cmd, "vehicle"));
    }

    #[test]
    fn test_match_score_exact() {
        let cmd = test_command();
        assert_eq!(command_match_score(&cmd, "create guest pass"), 1.0);
    }

    #[test]
    fn test_match_score_prefix() {
        let cmd = test_command();
        assert_eq!(command_match_score(&cmd, "create"), 0.9);
    }
}
