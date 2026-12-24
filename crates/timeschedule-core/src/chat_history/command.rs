/// What the day transcript keeps of a command's output: the exit code and at most three
/// known status or error lines. A command line, an environment dump and any other output
/// are never copied. Of a failed test report in TAP form it keeps the failed tests and
/// the count of failures. `None` when the command did not fail and said nothing known.
pub(crate) fn diagnostics(out: &str, code: Option<i64>, tool_error: bool) -> Option<String> {
    let code_label = code.map_or_else(|| "미상".to_owned(), |n| n.to_string());
    let mut result = format!("종료 코드 {code_label}");
    let failed = tool_error || code.is_some_and(|n| n != 0);
    let mut lines = Vec::new();
    for line in out.lines().map(str::trim) {
        if line.is_empty() || line.len() > 400 || line.chars().any(char::is_control) {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if line.contains(['"', '\'', '=', '{', '}', '@', '?'])
            || [
                "password",
                "passwd",
                "secret",
                "token",
                "authorization",
                "api_key",
                "api-key",
                "bearer ",
                "cookie",
                "private key",
                "://",
            ]
            .iter()
            .any(|word| lower.contains(word))
        {
            continue;
        }
        let status = [
            " - accepting connections",
            " - rejecting connections",
            " - no response",
        ]
        .iter()
        .any(|suffix| lower.ends_with(suffix))
            || lower.contains(": stopped (")
            || lower.starts_with("test result: ")
            || lower.starts_with("http/")
                && lower
                    .split_whitespace()
                    .nth(1)
                    .is_some_and(|s| s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit()));
        let diagnostic = [
            "error:",
            "fatal:",
            "failed to ",
            "cannot connect",
            "connection refused",
            "timed out",
            "timeout ",
            "not found",
            "connection was reset",
            "internal server error",
            "오류",
            "실패",
        ]
        .iter()
        .any(|term| lower.contains(term))
            || line.starts_with("not ok ")
            || line.starts_with("# fail ");
        if (status || failed && diagnostic) && !lines.contains(&line) {
            lines.push(line);
            if lines.len() == 3 {
                break;
            }
        }
    }
    if lines.is_empty() && !failed {
        return None;
    }
    for line in lines {
        result.push('\n');
        result.push_str(line);
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::diagnostics;

    #[test]
    fn a_failed_command_keeps_its_code_and_three_plain_lines_and_no_secret() {
        let out = "building\n\
            fatal: connection refused\n\
            API_TOKEN=hidden-private-value\n\
            error: Authorization failed for hidden-private-value\n\
            error: see https://example.test/hidden-private-value\n\
            {\"error\": \"hidden-private-value\"}\n\
            fatal: connection refused\n\
            127.0.0.1:55432 - no response\n\
            빌드 실패\n\
            error: a fourth line";
        assert_eq!(
            diagnostics(out, Some(7), false).unwrap(),
            "종료 코드 7\nfatal: connection refused\n127.0.0.1:55432 - no response\n빌드 실패"
        );
        let long = format!("error: {}", "x".repeat(400));
        assert_eq!(diagnostics(&long, Some(1), false).unwrap(), "종료 코드 1");
        // The tool said it failed and gave no code.
        assert_eq!(
            diagnostics("error: stopped", None, true).unwrap(),
            "종료 코드 미상\nerror: stopped"
        );
    }

    #[test]
    fn a_command_that_did_not_fail_keeps_only_a_known_status_line() {
        assert_eq!(diagnostics("true\nerror: none", Some(0), false), None);
        assert_eq!(
            diagnostics("engine: stopped (no virtualization)", Some(0), false).unwrap(),
            "종료 코드 0\nengine: stopped (no virtualization)"
        );
        // A whole test report is not copied, only what it says of failures.
        let tap = "TAP version 13\nok 1 - opens\nnot ok 2 - saves\n# tests 2\n# fail 1";
        assert_eq!(
            diagnostics(tap, Some(1), false).unwrap(),
            "종료 코드 1\nnot ok 2 - saves\n# fail 1"
        );
    }
}
