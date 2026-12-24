//! Splits a line typed in interactive mode into words.

use std::iter::Peekable;
use std::str::Chars;

const DOUBLE_QUOTE: char = '"';
const SINGLE_QUOTE: char = '\'';
const ESCAPE: char = '\\';

/// Splits on whitespace, keeping quoted text together: `set foo "a b"` has three words.
/// Double quotes allow escapes such as `\n` and `\"`. Returns `None` if a quote is not closed.
pub(crate) fn split_words(line: &str) -> Option<Vec<String>> {
    let mut characters = line.chars().peekable();
    let mut words = Vec::new();
    loop {
        while characters
            .next_if(|character| character.is_whitespace())
            .is_some()
        {}
        if characters.peek().is_none() {
            return Some(words);
        }
        words.push(read_word(&mut characters)?);
    }
}

fn read_word(characters: &mut Peekable<Chars>) -> Option<String> {
    let mut word = String::new();
    while let Some(character) = characters.next_if(|character| !character.is_whitespace()) {
        match character {
            DOUBLE_QUOTE | SINGLE_QUOTE => word.push_str(&read_quoted(characters, character)?),
            _ => word.push(character),
        }
    }
    Some(word)
}

/// Reads up to the closing quote. The opening quote has already been read.
fn read_quoted(characters: &mut Peekable<Chars>, quote: char) -> Option<String> {
    let mut text = String::new();
    loop {
        let character = characters.next()?;
        if character == quote {
            return Some(text);
        }
        if character == ESCAPE && quote == DOUBLE_QUOTE {
            text.push(unescape(characters.next()?));
            continue;
        }
        text.push(character);
    }
}

fn unescape(character: char) -> char {
    match character {
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_words(line: &str, expected: &[&str]) {
        assert_eq!(split_words(line).unwrap(), expected, "for {line:?}");
    }

    #[test]
    fn splits_on_whitespace() {
        assert_words("  set  foo\tbar ", &["set", "foo", "bar"]);
        assert_words("   ", &[]);
    }

    #[test]
    fn keeps_quoted_text_together() {
        assert_words(r#"set foo "hello world""#, &["set", "foo", "hello world"]);
        assert_words("set foo 'a \"b\"'", &["set", "foo", "a \"b\""]);
        assert_words(r#"set foo """#, &["set", "foo", ""]);
    }

    #[test]
    fn handles_escapes_only_in_double_quotes() {
        assert_words(r#""a\"b\n\\""#, &["a\"b\n\\"]);
        assert_words(r"'a\n'", &[r"a\n"]);
    }

    #[test]
    fn rejects_unclosed_quotes() {
        assert_eq!(split_words("set foo \"bar"), None);
        assert_eq!(split_words("set foo it's"), None);
    }
}
