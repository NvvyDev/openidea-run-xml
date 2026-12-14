const JVMARGS: &str = "org.gradle.jvmargs";

pub fn jvmargs(text: &str) -> Option<String> {
    let lines = logical_lines(text);
    let mut values = lines.iter().filter_map(|line| property(line)).filter(|(key, _)| *key == JVMARGS);
    values.next_back().map(|(_, value)| value.to_owned()).filter(|value| !value.is_empty())
}

fn logical_lines(text: &str) -> Vec<String> {
    let (lines, _) = text.lines().fold((Vec::new(), false), append_line);
    lines
}

fn append_line((mut lines, continues): (Vec<String>, bool), line: &str) -> (Vec<String>, bool) {
    let (content, next_continues) = continuation(line);
    match (continues, lines.last_mut()) {
        (true, Some(last)) => last.push_str(content.trim_start()),
        _ => lines.push(content.to_owned()),
    }
    (lines, next_continues)
}

fn continuation(line: &str) -> (&str, bool) {
    let backslashes = line.chars().rev().take_while(|c| *c == '\\').count();
    let continued = backslashes % 2 == 1 && !line.trim_start().starts_with(['#', '!']);
    if continued { (&line[..line.len() - 1], true) } else { (line, false) }
}

fn property(line: &str) -> Option<(&str, &str)> {
    line.split_once(['=', ':']).map(|(key, value)| (key.trim(), value.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_jvmargs_value_without_surrounding_whitespace() {
        assert_eq!(
            jvmargs("org.gradle.jvmargs = -Xmx4g -Dfile.encoding=UTF-8 \n").as_deref(),
            Some("-Xmx4g -Dfile.encoding=UTF-8")
        );
    }

    #[test]
    fn reads_a_jvmargs_value_after_a_colon() {
        assert_eq!(jvmargs("org.gradle.jvmargs: -Xmx4g").as_deref(), Some("-Xmx4g"));
    }

    #[test]
    fn ignores_commented_out_jvmargs() {
        assert_eq!(jvmargs("# org.gradle.jvmargs=-Xmx1g\n  ! org.gradle.jvmargs=-Xmx2g\n"), None);
    }

    #[test]
    fn takes_the_last_jvmargs_line() {
        assert_eq!(jvmargs("org.gradle.jvmargs=-Xmx1g\norg.gradle.jvmargs=-Xmx2g\n").as_deref(), Some("-Xmx2g"));
    }

    #[test]
    fn ignores_a_key_that_only_starts_with_jvmargs() {
        assert_eq!(jvmargs("org.gradle.jvmargs.extra=-Xmx1g"), None);
    }

    #[test]
    fn treats_an_empty_jvmargs_value_as_missing() {
        assert_eq!(jvmargs("org.gradle.jvmargs="), None);
    }

    #[test]
    fn joins_a_value_continued_with_a_backslash() {
        let properties = "org.gradle.jvmargs=-Xmx400m \\\n    -Dfile.encoding=UTF-8\norg.gradle.caching=true\n";

        assert_eq!(jvmargs(properties).as_deref(), Some("-Xmx400m -Dfile.encoding=UTF-8"));
    }

    #[test]
    fn keeps_an_escaped_backslash_at_the_end_without_continuing() {
        let properties = "org.gradle.jvmargs=-Dsample.dir=C:\\\\\norg.gradle.caching=true\n";

        assert_eq!(jvmargs(properties).as_deref(), Some("-Dsample.dir=C:\\\\"));
    }

    #[test]
    fn does_not_continue_a_comment_ending_with_a_backslash() {
        let after_comments =
            ["# build JVM \\\norg.gradle.jvmargs=-Xmx400m", "! build JVM \\\norg.gradle.jvmargs=-Xmx400m"];

        assert_eq!(after_comments.map(jvmargs), [Some("-Xmx400m".into()), Some("-Xmx400m".into())]);
    }
}
