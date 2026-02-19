/// Parse a permission rule into its tool name and pattern
pub fn parse_rule(rule: &str) -> (&str, Option<&str>) {
    // Rules like "Bash(git push:*)" or "WebSearch" or "mcp__foo__bar"
    if let Some(paren_start) = rule.find('(') {
        let tool = &rule[..paren_start];
        let pattern = rule[paren_start + 1..].trim_end_matches(')');
        (tool, Some(pattern))
    } else {
        (rule, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_bash_rule() {
        let (tool, pattern) = parse_rule("Bash(git push:*)");
        assert_eq!(tool, "Bash");
        assert_eq!(pattern, Some("git push:*"));
    }

    #[test]
    fn parse_simple_rule() {
        let (tool, pattern) = parse_rule("WebSearch");
        assert_eq!(tool, "WebSearch");
        assert_eq!(pattern, None);
    }

    #[test]
    fn parse_mcp_rule() {
        let (tool, pattern) = parse_rule("mcp__XcodeBuildMCP__build_sim");
        assert_eq!(tool, "mcp__XcodeBuildMCP__build_sim");
        assert_eq!(pattern, None);
    }
}
