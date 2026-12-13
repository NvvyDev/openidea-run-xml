use std::iter::Peekable;
use std::str::Chars;

pub fn split(line: &str) -> Vec<String> {
    let mut words = Words::default();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        words.read(c, &mut chars);
    }
    words.finish()
}

#[derive(Default)]
struct Words {
    done: Vec<String>,
    current: String,
    started: bool,
    quoted: bool,
}

impl Words {
    fn read(&mut self, c: char, rest: &mut Peekable<Chars>) {
        match c {
            '\\' if rest.next_if_eq(&'"').is_some() => self.push('"'),
            '"' => self.toggle_quote(),
            c if c.is_whitespace() && !self.quoted => self.end_word(),
            c => self.push(c),
        }
    }

    fn push(&mut self, c: char) {
        self.current.push(c);
        self.started = true;
    }

    fn toggle_quote(&mut self) {
        self.quoted = !self.quoted;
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
    fn splits_an_empty_line_into_no_words() {
        assert!(split("   ").is_empty());
    }
}
