//! Query parsing for search expressions.
//!
//! Supports simple queries, quoted phrases, and filter syntax.

use std::collections::HashMap;

/// A parsed search query with extracted components.
#[derive(Debug, Clone, Default)]
pub struct ParsedQuery {
    /// Main search terms (unquoted)
    pub terms: Vec<String>,
    /// Exact phrases (quoted strings)
    pub phrases: Vec<String>,
    /// Type filters (type:unit, type:person)
    pub type_filters: Vec<String>,
    /// Keyword filters (status:active, role:resident)
    pub keyword_filters: HashMap<String, String>,
    /// Original query string
    pub raw: String,
}

impl ParsedQuery {
    /// Check if the query is empty.
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty() && self.phrases.is_empty()
    }

    /// Get the search text (terms + phrases combined).
    pub fn search_text(&self) -> String {
        let mut parts: Vec<String> = self.terms.clone();
        parts.extend(self.phrases.iter().map(|p| format!("\"{}\"", p)));
        parts.join(" ")
    }
}

/// Query parser for extracting structured queries from search strings.
pub struct QueryParser;

impl QueryParser {
    /// Parse a query string into structured components.
    ///
    /// Supported syntax:
    /// - Simple terms: `john doe` (OR by default)
    /// - Exact phrases: `"john doe"`
    /// - Type filter: `type:unit` or `@unit`
    /// - Keyword filter: `status:active`
    pub fn parse(query: &str) -> ParsedQuery {
        let mut parsed = ParsedQuery {
            raw: query.to_string(),
            ..Default::default()
        };

        let mut current_term = String::new();
        let mut in_quotes = false;
        let mut chars = query.chars().peekable();

        while let Some(c) = chars.next() {
            match c {
                '"' => {
                    if in_quotes {
                        // End of quoted phrase
                        if !current_term.is_empty() {
                            parsed.phrases.push(current_term.clone());
                            current_term.clear();
                        }
                        in_quotes = false;
                    } else {
                        // Start of quoted phrase
                        if !current_term.is_empty() {
                            Self::add_term_or_filter(&mut parsed, &current_term);
                            current_term.clear();
                        }
                        in_quotes = true;
                    }
                }
                ' ' | '\t' if !in_quotes => {
                    if !current_term.is_empty() {
                        Self::add_term_or_filter(&mut parsed, &current_term);
                        current_term.clear();
                    }
                }
                '@' if !in_quotes && current_term.is_empty() => {
                    // Shorthand type filter: @unit -> type:unit
                    let mut type_name = String::new();
                    while let Some(&next_c) = chars.peek() {
                        if next_c.is_alphanumeric() || next_c == '_' {
                            type_name.push(chars.next().unwrap());
                        } else {
                            break;
                        }
                    }
                    if !type_name.is_empty() {
                        parsed.type_filters.push(type_name.to_lowercase());
                    }
                }
                _ => {
                    current_term.push(c);
                }
            }
        }

        // Handle remaining term
        if !current_term.is_empty() {
            if in_quotes {
                parsed.phrases.push(current_term);
            } else {
                Self::add_term_or_filter(&mut parsed, &current_term);
            }
        }

        parsed
    }

    fn add_term_or_filter(parsed: &mut ParsedQuery, term: &str) {
        if let Some((key, value)) = term.split_once(':') {
            let key_lower = key.to_lowercase();
            let value_lower = value.to_lowercase();

            if key_lower == "type" {
                parsed.type_filters.push(value_lower);
            } else {
                parsed.keyword_filters.insert(key_lower, value_lower);
            }
        } else {
            parsed.terms.push(term.to_lowercase());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_terms() {
        let parsed = QueryParser::parse("john doe");
        assert_eq!(parsed.terms, vec!["john", "doe"]);
        assert!(parsed.phrases.is_empty());
        assert!(parsed.type_filters.is_empty());
    }

    #[test]
    fn test_quoted_phrase() {
        let parsed = QueryParser::parse("\"john doe\" unit");
        assert_eq!(parsed.phrases, vec!["john doe"]);
        assert_eq!(parsed.terms, vec!["unit"]);
    }

    #[test]
    fn test_type_filter() {
        let parsed = QueryParser::parse("john type:unit");
        assert_eq!(parsed.terms, vec!["john"]);
        assert_eq!(parsed.type_filters, vec!["unit"]);
    }

    #[test]
    fn test_shorthand_type() {
        let parsed = QueryParser::parse("@person john");
        assert_eq!(parsed.type_filters, vec!["person"]);
        assert_eq!(parsed.terms, vec!["john"]);
    }

    #[test]
    fn test_keyword_filter() {
        let parsed = QueryParser::parse("john status:active");
        assert_eq!(parsed.terms, vec!["john"]);
        assert_eq!(
            parsed.keyword_filters.get("status"),
            Some(&"active".to_string())
        );
    }

    #[test]
    fn test_complex_query() {
        let parsed = QueryParser::parse("@unit \"building a\" 101 status:vacant");
        assert_eq!(parsed.type_filters, vec!["unit"]);
        assert_eq!(parsed.phrases, vec!["building a"]);
        assert_eq!(parsed.terms, vec!["101"]);
        assert_eq!(
            parsed.keyword_filters.get("status"),
            Some(&"vacant".to_string())
        );
    }

    #[test]
    fn test_search_text() {
        let parsed = QueryParser::parse("john \"smith family\"");
        assert_eq!(parsed.search_text(), "john \"smith family\"");
    }
}
