// rules.rs
//
// Reads the rules file (FR-15, ADR-007). (Person B)
// One rule per line, in the style of monit (T-028):
//
//   if name = yes and cpu > 80 for 10s then renice 10
//   if cmdline contains "backup.sh" and mem >= 25 for 1m then pause cooldown 10m
//   if user = alice and rss > 2G for 30s then warn
//
//   matchers: name = <exact name> | cmdline contains "<text>" | user = <name or uid>
//             (at least one; joined with "and"; each kind at most once)
//   test:     cpu (percent of one core) | mem (percent of memory) | rss (K/M/G)
//             followed by >, >=, < or <= and a number (exactly one test)
//   duration: a whole number followed by s or m
//   action:   warn | renice <-20..19> | pause      (never kill, K-015)
//
// '#' starts a comment; empty lines are ignored. Any mistake stops the whole
// file with the line number (fail closed, SEC-31), so a typo can't silently
// drop a rule. The numbers in a rule are written by the user; LPM itself
// adds no thresholds or default cooldowns (constants rule).

use crate::actions::{COMM_MAX_LENGTH, NICE_MAX, NICE_MIN};
use crate::model::ProcessInfo;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Metric {
    CpuPercent,
    MemoryPercent,
    RssKib,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Comparison {
    Greater,
    GreaterOrEqual,
    Less,
    LessOrEqual,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RuleAction {
    Warn,
    Renice(i32),
    Pause,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub line_number: usize,
    pub text: String,
    pub name_equals: Option<String>,
    pub cmdline_contains: Option<String>,
    pub user_equals: Option<String>,
    pub metric: Metric,
    pub comparison: Comparison,
    pub threshold: f64,
    pub hold_for_ms: u64,
    pub action: RuleAction,
    pub cooldown_ms: Option<u64>,
}

// Reads and checks the rules file. The file must belong to the user and
// must not be writable by others, so `sudo lpm watch` can't be tricked
// into running rules someone else wrote (SEC-08).
pub fn load_rules_file(path: String) -> Result<Vec<Rule>, String> {
    check_rules_file_owner(path.clone())?;
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => return Err(format!("could not read {}: {}", path, error)),
    };
    match parse_rules_text(text) {
        Ok(rules) => Ok(rules),
        Err(errors) => Err(format!("{} has errors:\n  {}", path, errors.join("\n  "))),
    }
}

// Parses every line. Returns all rules, or every error found (each with its
// line number) so the user can fix them in one go.
pub fn parse_rules_text(text: String) -> Result<Vec<Rule>, Vec<String>> {
    let mut rules = Vec::new();
    let mut errors = Vec::new();
    let mut line_number = 0;
    for line in text.lines() {
        line_number += 1;
        let without_comment = match line.find('#') {
            Some(position) => line[..position].to_string(),
            None => line.to_string(),
        };
        if without_comment.trim().is_empty() {
            continue;
        }
        match parse_rule_line(without_comment.trim().to_string(), line_number) {
            Ok(rule) => rules.push(rule),
            Err(error) => errors.push(format!("line {}: {}", line_number, error)),
        }
    }
    if errors.is_empty() {
        Ok(rules)
    } else {
        Err(errors)
    }
}

// Parses one rule line (see the grammar at the top of the file).
pub fn parse_rule_line(line: String, line_number: usize) -> Result<Rule, String> {
    let tokens = split_rule_tokens(line.clone())?;
    let mut position = 0;
    expect_word(&tokens, &mut position, "if")?;

    let mut name_equals: Option<String> = None;
    let mut cmdline_contains: Option<String> = None;
    let mut user_equals: Option<String> = None;
    let mut test: Option<(Metric, Comparison, f64)> = None;

    // Conditions separated by "and", until "for".
    loop {
        let word = next_token(&tokens, &mut position, "a condition")?;
        if word == "name" {
            expect_word(&tokens, &mut position, "=")?;
            let value = next_token(&tokens, &mut position, "a process name")?;
            if value.chars().count() > COMM_MAX_LENGTH {
                return Err(format!(
                    "the kernel keeps only {} characters of a name; use cmdline contains \"{}\" instead",
                    COMM_MAX_LENGTH, value
                ));
            }
            if name_equals.is_some() {
                return Err(String::from("'name' is used twice"));
            }
            name_equals = Some(value);
        } else if word == "cmdline" {
            expect_word(&tokens, &mut position, "contains")?;
            let value = next_token(&tokens, &mut position, "the text to look for")?;
            if cmdline_contains.is_some() {
                return Err(String::from("'cmdline' is used twice"));
            }
            cmdline_contains = Some(value);
        } else if word == "user" {
            expect_word(&tokens, &mut position, "=")?;
            let value = next_token(&tokens, &mut position, "a user name or number")?;
            if user_equals.is_some() {
                return Err(String::from("'user' is used twice"));
            }
            user_equals = Some(value);
        } else if word == "cpu" || word == "mem" || word == "rss" {
            if test.is_some() {
                return Err(String::from(
                    "only one of cpu, mem or rss can be tested per rule",
                ));
            }
            let operator = next_token(&tokens, &mut position, "an operator (>, >=, <, <=)")?;
            let value = next_token(&tokens, &mut position, "a number")?;
            test = Some(parse_test(word, operator, value)?);
        } else {
            return Err(format!(
                "expected name, cmdline, user, cpu, mem or rss, found '{}'",
                word
            ));
        }

        let separator = next_token(&tokens, &mut position, "'and' or 'for'")?;
        if separator == "and" {
            continue;
        }
        if separator == "for" {
            break;
        }
        return Err(format!("expected 'and' or 'for', found '{}'", separator));
    }

    if name_equals.is_none() && cmdline_contains.is_none() && user_equals.is_none() {
        return Err(String::from(
            "a rule needs at least one of name, cmdline or user, so it can't act on every process",
        ));
    }
    let (metric, comparison, threshold) = match test {
        Some(found) => found,
        None => return Err(String::from("a rule needs one test: cpu, mem or rss")),
    };

    let hold_for_ms = parse_duration_ms(next_token(
        &tokens,
        &mut position,
        "a duration such as 10s",
    )?)?;
    expect_word(&tokens, &mut position, "then")?;
    let action_word = next_token(&tokens, &mut position, "warn, renice or pause")?;
    let action = if action_word == "warn" {
        RuleAction::Warn
    } else if action_word == "pause" {
        RuleAction::Pause
    } else if action_word == "renice" {
        let value = next_token(&tokens, &mut position, "a nice value")?;
        match value.parse::<i32>() {
            Ok(nice) if nice >= NICE_MIN && nice <= NICE_MAX => RuleAction::Renice(nice),
            _ => {
                return Err(format!(
                    "renice needs a whole number from {} to {}, not '{}'",
                    NICE_MIN, NICE_MAX, value
                ));
            }
        }
    } else if action_word == "kill" {
        return Err(String::from(
            "rules can only warn, renice or pause; they never kill (K-015)",
        ));
    } else {
        return Err(format!(
            "expected warn, renice or pause, found '{}'",
            action_word
        ));
    };

    let mut cooldown_ms = None;
    if position < tokens.len() {
        expect_word(&tokens, &mut position, "cooldown")?;
        cooldown_ms = Some(parse_duration_ms(next_token(
            &tokens,
            &mut position,
            "a duration such as 5m",
        )?)?);
    }
    if position < tokens.len() {
        return Err(format!("unexpected '{}' at the end", tokens[position]));
    }

    Ok(Rule {
        line_number,
        text: line,
        name_equals,
        cmdline_contains,
        user_equals,
        metric,
        comparison,
        threshold,
        hold_for_ms,
        action,
        cooldown_ms,
    })
}

// True when the rule's matchers all fit the process (they are ANDed).
pub fn rule_matches_process(rule: &Rule, process: &ProcessInfo) -> bool {
    if let Some(name) = &rule.name_equals {
        if process.name != *name {
            return false;
        }
    }
    if let Some(text) = &rule.cmdline_contains {
        if !process.cmdline.contains(text.as_str()) {
            return false;
        }
    }
    if let Some(user) = &rule.user_equals {
        // A user can be written as a name or as a number (like pgrep -u,
        // which uses the effective user).
        if process.user_name != *user && process.effective_uid.to_string() != *user {
            return false;
        }
    }
    true
}

// The value a rule measures for this process; None if it isn't known yet
// (CPU needs two readings).
pub fn metric_value(metric: Metric, process: &ProcessInfo) -> Option<f64> {
    match metric {
        Metric::CpuPercent => process.cpu_percent_per_core,
        Metric::MemoryPercent => Some(process.memory_percent),
        Metric::RssKib => Some(process.rss_kib as f64),
    }
}

// True when `value` passes the rule's test.
pub fn test_passes(value: f64, comparison: Comparison, threshold: f64) -> bool {
    match comparison {
        Comparison::Greater => value > threshold,
        Comparison::GreaterOrEqual => value >= threshold,
        Comparison::Less => value < threshold,
        Comparison::LessOrEqual => value <= threshold,
    }
}

// Reads "cpu > 80", "mem >= 25" or "rss > 2G".
fn parse_test(
    metric_word: String,
    operator: String,
    value: String,
) -> Result<(Metric, Comparison, f64), String> {
    let comparison = match operator.as_str() {
        ">" => Comparison::Greater,
        ">=" => Comparison::GreaterOrEqual,
        "<" => Comparison::Less,
        "<=" => Comparison::LessOrEqual,
        _ => return Err(format!("expected >, >=, < or <=, found '{}'", operator)),
    };
    if metric_word == "rss" {
        return Ok((Metric::RssKib, comparison, parse_size_kib(value)? as f64));
    }
    let number: f64 = match value.parse() {
        Ok(number) if number >= 0.0 => number,
        _ => return Err(format!("'{}' is not a number", value)),
    };
    let metric = if metric_word == "cpu" {
        Metric::CpuPercent
    } else {
        Metric::MemoryPercent
    };
    Ok((metric, comparison, number))
}

// Reads a size such as "512K", "300M" or "2G" into KiB (1 M = 1024 K).
pub fn parse_size_kib(text: String) -> Result<u64, String> {
    let error = format!("'{}' is not a size such as 512K, 300M or 2G", text);
    if text.len() < 2 {
        return Err(error);
    }
    let (number_part, unit) = text.split_at(text.len() - 1);
    let number: u64 = match number_part.parse() {
        Ok(number) => number,
        Err(_) => return Err(error),
    };
    match unit {
        "K" | "k" => Ok(number),
        "M" | "m" => Ok(number * 1024),
        "G" | "g" => Ok(number * 1024 * 1024),
        _ => Err(error),
    }
}

// Reads "10s" or "5m" into milliseconds.
pub fn parse_duration_ms(text: String) -> Result<u64, String> {
    let error = format!("'{}' is not a duration such as 10s or 5m", text);
    if text.len() < 2 {
        return Err(error);
    }
    let (number_part, unit) = text.split_at(text.len() - 1);
    let number: u64 = match number_part.parse() {
        Ok(number) => number,
        Err(_) => return Err(error),
    };
    match unit {
        "s" => Ok(number * 1000),
        "m" => Ok(number * 60 * 1000),
        _ => Err(error),
    }
}

// Splits a rule into words. Text in double quotes stays one word, and the
// operators =, >, >=, <, <= are separate words even without spaces, so
// "cpu>80" and "cpu > 80" both work.
pub fn split_rule_tokens(line: String) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let characters: Vec<char> = line.chars().collect();
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        if character == '"' {
            // Everything up to the closing quote is one word.
            let mut quoted = String::new();
            index += 1;
            while index < characters.len() && characters[index] != '"' {
                quoted.push(characters[index]);
                index += 1;
            }
            if index >= characters.len() {
                return Err(String::from("a quote (\") is not closed"));
            }
            push_word(&mut tokens, &mut current);
            tokens.push(quoted);
        } else if character.is_whitespace() {
            push_word(&mut tokens, &mut current);
        } else if character == '=' || character == '>' || character == '<' {
            push_word(&mut tokens, &mut current);
            if (character == '>' || character == '<')
                && index + 1 < characters.len()
                && characters[index + 1] == '='
            {
                tokens.push(format!("{}=", character));
                index += 1;
            } else {
                tokens.push(character.to_string());
            }
        } else {
            current.push(character);
        }
        index += 1;
    }
    push_word(&mut tokens, &mut current);
    Ok(tokens)
}

fn push_word(tokens: &mut Vec<String>, current: &mut String) {
    if !current.is_empty() {
        tokens.push(current.clone());
        current.clear();
    }
}

fn next_token(tokens: &Vec<String>, position: &mut usize, what: &str) -> Result<String, String> {
    if *position >= tokens.len() {
        return Err(format!("the line ends where {} was expected", what));
    }
    let token = tokens[*position].clone();
    *position += 1;
    Ok(token)
}

fn expect_word(tokens: &Vec<String>, position: &mut usize, word: &str) -> Result<(), String> {
    let found = next_token(tokens, position, &format!("'{}'", word))?;
    if found == word {
        Ok(())
    } else {
        Err(format!("expected '{}', found '{}'", word, found))
    }
}

// The rules file must be owned by the user running LPM and must not be
// writable by group or others (SEC-08, like sshd's StrictModes).
#[cfg(target_os = "linux")]
fn check_rules_file_owner(path: String) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;

    let metadata = match std::fs::metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) => return Err(format!("could not read {}: {}", path, error)),
    };
    if metadata.uid() != crate::audit::current_effective_uid() {
        return Err(format!(
            "{} belongs to another user; refusing to use it",
            path
        ));
    }
    if metadata.mode() & 0o022 != 0 {
        return Err(format!(
            "{} can be changed by other users; refusing to use it (chmod go-w {})",
            path, path
        ));
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn check_rules_file_owner(_path: String) -> Result<(), String> {
    Ok(())
}

// Unit test U-07 (design/test-spec.md): the rule parser.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_full_rule() {
        let rule = parse_rule_line(
            String::from(
                "if name = yes and user = alice cpu > 80 for 10s then renice 10 cooldown 5m",
            ),
            3,
        );
        // "user = alice cpu" is missing an "and": that's an error.
        assert!(rule.is_err());

        let rule = parse_rule_line(
            String::from(
                "if name = yes and user = alice and cpu>80 for 10s then renice 10 cooldown 5m",
            ),
            3,
        )
        .unwrap();
        assert_eq!(rule.line_number, 3);
        assert_eq!(rule.name_equals, Some(String::from("yes")));
        assert_eq!(rule.user_equals, Some(String::from("alice")));
        assert_eq!(rule.metric, Metric::CpuPercent);
        assert_eq!(rule.comparison, Comparison::Greater);
        assert_eq!(rule.threshold, 80.0);
        assert_eq!(rule.hold_for_ms, 10000);
        assert_eq!(rule.action, RuleAction::Renice(10));
        assert_eq!(rule.cooldown_ms, Some(300000));
    }

    #[test]
    fn quoted_text_and_sizes() {
        let rule = parse_rule_line(
            String::from("if cmdline contains \"backup job.sh\" and rss >= 2G for 1m then pause"),
            1,
        )
        .unwrap();
        assert_eq!(rule.cmdline_contains, Some(String::from("backup job.sh")));
        assert_eq!(rule.metric, Metric::RssKib);
        assert_eq!(rule.threshold, 2.0 * 1024.0 * 1024.0);
        assert_eq!(rule.action, RuleAction::Pause);
        assert_eq!(rule.cooldown_ms, None);
    }

    #[test]
    fn mistakes_are_reported_with_line_numbers() {
        let text = String::from(
            "# comment\n\nif name = yes and cpu > 80 for 10s then warn\nif cpu > 80 for 10s then warn\nif name = yes and cpu > 80 for 10s then kill\nif name = a_very_long_process_name and cpu > 1 for 1s then warn\n",
        );
        let errors = parse_rules_text(text).unwrap_err();
        assert_eq!(errors.len(), 3);
        assert!(errors[0].starts_with("line 4:"));
        assert!(errors[1].starts_with("line 5:"));
        assert!(errors[1].contains("never kill"));
        assert!(errors[2].starts_with("line 6:"));
    }

    #[test]
    fn bad_values_are_errors() {
        assert!(
            parse_rule_line(String::from("if name = a and cpu > x for 1s then warn"), 1).is_err()
        );
        assert!(
            parse_rule_line(String::from("if name = a and cpu > 1 for 1h then warn"), 1).is_err()
        );
        assert!(
            parse_rule_line(
                String::from("if name = a and cpu > 1 for 1s then renice 20"),
                1
            )
            .is_err()
        );
        assert!(
            parse_rule_line(
                String::from("if name = a and cpu > 1 and mem > 1 for 1s then warn"),
                1
            )
            .is_err()
        );
        assert!(
            parse_rule_line(
                String::from("if cmdline contains \"open for 1s then warn"),
                1
            )
            .is_err()
        );
        assert!(
            parse_rule_line(
                String::from("if name = a and cpu > 1 for 1s then warn extra"),
                1
            )
            .is_err()
        );
    }
}
