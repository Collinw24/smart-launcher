//! Nom-based parser for launcher query grammar.
//!
//! Supports:
//! - `"204"` → Entity reference
//! - `">new"` → Command mode
//! - `"204 /note Leaking faucet"` → Entity + Action + Payload
//! - `"/call"` → Contextual action
//! - `"john smith"` → Plain search

use nom::{
    branch::alt,
    bytes::complete::take_while1,
    character::complete::{alphanumeric1, char, space1},
    combinator::{map, opt, recognize, rest},
    sequence::{preceded, tuple},
    IResult,
};

use super::ast::ParsedQuery;

pub fn parse_query(input: &str) -> ParsedQuery {
    let input = input.trim();

    if input.is_empty() {
        return ParsedQuery::Search {
            text: String::new(),
        };
    }

    parse_query_inner(input)
        .map(|(_, parsed)| parsed)
        .unwrap_or_else(|_| ParsedQuery::Search {
            text: input.to_string(),
        })
}

fn parse_query_inner(input: &str) -> IResult<&str, ParsedQuery> {
    alt((
        parse_command,
        parse_entity_action,
        parse_contextual_action,
        parse_entity,
        parse_search,
    ))(input)
}

fn parse_command(input: &str) -> IResult<&str, ParsedQuery> {
    map(
        preceded(
            char('>'),
            take_while1(|c: char| c.is_alphanumeric() || c == '-' || c == '_'),
        ),
        |name: &str| ParsedQuery::Command {
            name: name.to_string(),
        },
    )(input)
}

fn parse_entity_action(input: &str) -> IResult<&str, ParsedQuery> {
    map(
        tuple((
            parse_identifier,
            space1,
            preceded(char('/'), alphanumeric1),
            opt(preceded(space1, rest)),
        )),
        |(entity, _, action, payload): (&str, &str, &str, Option<&str>)| {
            ParsedQuery::EntityAction {
                entity: entity.to_string(),
                action: action.to_string(),
                payload: payload
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty()),
            }
        },
    )(input)
}

fn parse_contextual_action(input: &str) -> IResult<&str, ParsedQuery> {
    map(
        tuple((
            preceded(char('/'), alphanumeric1),
            opt(preceded(space1, rest)),
        )),
        |(action, payload): (&str, Option<&str>)| ParsedQuery::ContextualAction {
            action: action.to_string(),
            payload: payload
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        },
    )(input)
}

fn parse_entity(input: &str) -> IResult<&str, ParsedQuery> {
    let (remaining, id) = recognize(take_while1(|c: char| c.is_alphanumeric() || c == '-'))(input)?;

    if !remaining.is_empty() {
        return Err(nom::Err::Error(nom::error::Error::new(
            remaining,
            nom::error::ErrorKind::Eof,
        )));
    }

    let looks_like_entity = id.chars().any(|c| c.is_numeric()) || id.len() <= 6;

    if looks_like_entity {
        Ok((
            remaining,
            ParsedQuery::Entity {
                identifier: id.to_string(),
            },
        ))
    } else {
        Ok((
            remaining,
            ParsedQuery::Search {
                text: id.to_string(),
            },
        ))
    }
}

fn parse_search(input: &str) -> IResult<&str, ParsedQuery> {
    Ok((
        "",
        ParsedQuery::Search {
            text: input.to_string(),
        },
    ))
}

fn parse_identifier(input: &str) -> IResult<&str, &str> {
    recognize(take_while1(|c: char| c.is_alphanumeric() || c == '-'))(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_command() {
        let result = parse_query(">new-guest-pass");
        assert_eq!(
            result,
            ParsedQuery::Command {
                name: "new-guest-pass".to_string()
            }
        );
    }

    #[test]
    fn test_parse_entity_action() {
        let result = parse_query("204 /note Leaking faucet");
        assert_eq!(
            result,
            ParsedQuery::EntityAction {
                entity: "204".to_string(),
                action: "note".to_string(),
                payload: Some("Leaking faucet".to_string()),
            }
        );
    }

    #[test]
    fn test_parse_entity_action_no_payload() {
        let result = parse_query("204 /archive");
        assert_eq!(
            result,
            ParsedQuery::EntityAction {
                entity: "204".to_string(),
                action: "archive".to_string(),
                payload: None,
            }
        );
    }

    #[test]
    fn test_parse_contextual_action() {
        let result = parse_query("/call");
        assert_eq!(
            result,
            ParsedQuery::ContextualAction {
                action: "call".to_string(),
                payload: None,
            }
        );
    }

    #[test]
    fn test_parse_contextual_action_with_payload() {
        let result = parse_query("/note Fix this later");
        assert_eq!(
            result,
            ParsedQuery::ContextualAction {
                action: "note".to_string(),
                payload: Some("Fix this later".to_string()),
            }
        );
    }

    #[test]
    fn test_parse_entity_numeric() {
        let result = parse_query("204");
        assert_eq!(
            result,
            ParsedQuery::Entity {
                identifier: "204".to_string()
            }
        );
    }

    #[test]
    fn test_parse_entity_short() {
        let result = parse_query("A-101");
        assert_eq!(
            result,
            ParsedQuery::Entity {
                identifier: "A-101".to_string()
            }
        );
    }

    #[test]
    fn test_parse_plain_search() {
        let result = parse_query("john smith");
        assert_eq!(
            result,
            ParsedQuery::Search {
                text: "john smith".to_string()
            }
        );
    }

    #[test]
    fn test_parse_long_word_as_search() {
        let result = parse_query("maintenance");
        assert_eq!(
            result,
            ParsedQuery::Search {
                text: "maintenance".to_string()
            }
        );
    }

    #[test]
    fn test_whitespace_handling() {
        let result = parse_query("  204  ");
        assert_eq!(
            result,
            ParsedQuery::Entity {
                identifier: "204".to_string()
            }
        );
    }

    #[test]
    fn test_empty_input() {
        let result = parse_query("");
        assert_eq!(
            result,
            ParsedQuery::Search {
                text: String::new()
            }
        );
    }
}
