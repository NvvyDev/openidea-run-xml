use std::iter::Peekable;
use std::str::Chars;

const DOUBLE_QUOTE: &[char] = &['"'];
const DOUBLE_AND_SINGLE_QUOTES: &[char] = &['"', '\''];

pub fn split(line: &str) -> Vec<String> {
    split_grouping(line, DOUBLE_QUOTE)
}

pub fn split_allowing_single_quotes(line: &str) -> Vec<String> {
    split_grouping(line, DOUBLE_AND_SINGLE_QUOTES)
}

fn split_grouping(line: &str, quotes: &'static [char]) -> Vec<String> {
    let mut words = Words { quotes, done: Vec::new(), current: String::new(), started: false, open: None };
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        words.read(c, &mut chars);
    }
    words.finish()
}

struct Words {
    quotes: &'static [char],
    done: Vec<String>,
    current: String,
    started: bool,
    open: Option<char>,
}

impl Words {
    fn read(&mut self, c: char, rest: &mut Peekable<Chars>) {
        match c {
            c if self.toggles(c) => self.toggle_quote(c),
            '\\' => self.escape(rest),
            c if c.is_whitespace() && self.open.is_none() => self.end_word(),
            c => self.push(c),
        }
    }

    fn toggles(&self, c: char) -> bool {
        self.open.map_or(self.quotes.contains(&c), |open| open == c)
    }

    fn escape(&mut self, rest: &mut Peekable<Chars>) {
        let escaped_quote = rest.next_if(|next| self.toggles(*next));
        self.push(escaped_quote.unwrap_or('\\'));
    }

    fn push(&mut self, c: char) {
        self.current.push(c);
        self.started = true;
    }

    fn toggle_quote(&mut self, c: char) {
        self.open = if self.open.is_some() { None } else { Some(c) };
        self.started = true;
    }

    fn end_word(&mut self) {
        if self.started {
            self.done.push(std::mem::take(&mut self.current));
            self.started = false;
        }
    }

    fn finish(mut self) -> Vec<String> {
        self.end_word();
        self.done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_words_at_whitespace() {
        assert_eq!(split("  --continue   -Pa=b "), ["--continue", "-Pa=b"]);
    }

    #[test]
    fn keeps_quoted_words_together_without_the_quotes() {
        assert_eq!(split(r#"-Psuite="smoke tests" x"#), ["-Psuite=smoke tests", "x"]);
    }

    #[test]
    fn keeps_an_empty_quoted_word() {
        assert_eq!(split(r#"a "" b"#), ["a", "", "b"]);
    }

    #[test]
    fn unescapes_a_backslash_before_a_quote() {
        assert_eq!(split(r#"say \"hi\""#), ["say", "\"hi\""]);
    }

    #[test]
    fn keeps_a_backslash_before_anything_else() {
        assert_eq!(split(r"C:\tmp\out"), [r"C:\tmp\out"]);
    }

    #[test]
    fn groups_single_quoted_words_when_single_quotes_are_allowed() {
        assert_eq!(split_allowing_single_quotes("--tests 'com.example.*'"), ["--tests", "com.example.*"]);
    }

    #[test]
    fn keeps_a_double_quote_inside_single_quotes() {
        assert_eq!(split_allowing_single_quotes(r#"'say "hi"'"#), [r#"say "hi""#]);
    }

    #[test]
    fn keeps_single_quotes_when_only_double_quotes_group() {
        assert_eq!(split("'a b'"), ["'a", "b'"]);
    }

    #[test]
    fn splits_an_empty_line_into_no_words() {
        assert!(split("   ").is_empty());
    }
}
