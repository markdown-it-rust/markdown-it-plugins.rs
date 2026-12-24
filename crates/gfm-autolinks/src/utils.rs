use once_cell::sync::Lazy;
use std::str;
use unicode_categories::UnicodeCategories;

use crate::ctype::{isalpha, isspace};

pub fn check_domain(data: &[u8], allow_short: bool) -> Option<usize> {
    let mut np = 0;
    let mut uscore1 = 0;
    let mut uscore2 = 0;

    // don't allow empty domain names
    if data.is_empty() {
        return None;
    }

    for (i, c) in unsafe { str::from_utf8_unchecked(data) }.char_indices() {
        #[cfg(test)]
        crate::steps::count(c.len_utf8());
        if c == '_' {
            uscore2 += 1;
        } else if c == '.' {
            uscore1 = uscore2;
            uscore2 = 0;
            np += 1;
        } else if !is_domain_char(c) {
            if uscore1 == 0 && uscore2 == 0 && (allow_short || np > 0) {
                return Some(i);
            }
            return None;
        }
    }

    if (uscore1 > 0 || uscore2 > 0) && np <= 10 {
        None
    } else if allow_short || np > 0 {
        Some(data.len())
    } else {
        None
    }
}

/// Test if a domain name goes on over a character.
pub fn is_domain_char(ch: char) -> bool {
    // Most characters are ASCII, and `is_punctuation` searches several tables.
    ch.is_ascii_alphanumeric()
        || matches!(ch, '_' | '.' | '-')
        || (!ch.is_whitespace() && !ch.is_punctuation())
}

/// The end of the link whose domain name ends at `domain_end`, before
/// [`autolink_delim`] cuts what is not part of it.
///
/// A `<` ends the link too, as that function cuts at the first one,
/// so nothing past it is read.
pub fn extend_link(contents: &[u8], domain_end: usize) -> usize {
    let rest = &contents[domain_end..];
    let len = rest
        .iter()
        .position(|&b| isspace(b) || b == b'<')
        .unwrap_or(rest.len());
    #[cfg(test)]
    crate::steps::count(len);
    domain_end + len
}

/// Ensure URL is correctly terminated by a delimiter.
pub fn autolink_delim(data: &[u8], mut link_end: usize) -> usize {
    static LINK_END_ASSORTMENT: Lazy<[bool; 256]> = Lazy::new(|| {
        let mut sc = [false; 256];
        for c in &[
            b'?', b'!', b'.', b',', b':', b'*', b'_', b'~', b'\'', b'"', b'[', b']',
        ] {
            sc[*c as usize] = true;
        }
        sc
    });

    if let Some(i) = data.iter().take(link_end).position(|&b| b == b'<') {
        link_end = i;
    }

    // The parentheses in `data[..link_end]`, as `(opening, closing)`: counted
    // at the first trailing `)` and kept in step from there. (Counting them
    // again at each one takes quadratic time on a long run of `)`.)
    let mut parens: Option<(usize, usize)> = None;

    while link_end > 0 {
        let cclose = data[link_end - 1];

        if LINK_END_ASSORTMENT[cclose as usize] {
            link_end -= 1;
        } else if cclose == b';' {
            let mut new_end = link_end - 2;

            while new_end > 0 && isalpha(data[new_end]) {
                new_end -= 1;
            }

            if new_end < link_end - 2 && data[new_end] == b'&' {
                link_end = new_end;
            } else {
                link_end -= 1;
            }
        } else if cclose == b')' {
            let (opening, closing) = parens.get_or_insert_with(|| count_parens(&data[..link_end]));

            if closing <= opening {
                break;
            }

            // The only step that takes a parenthesis off the end.
            *closing -= 1;
            link_end -= 1;
        } else {
            break;
        }
    }

    link_end
}

/// The number of `(` and of `)` in `data`.
fn count_parens(data: &[u8]) -> (usize, usize) {
    #[cfg(test)]
    crate::steps::count(data.len());
    data.iter().fold((0, 0), |(opening, closing), b| match b {
        b'(' => (opening + 1, closing),
        b')' => (opening, closing + 1),
        _ => (opening, closing),
    })
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{autolink_delim, is_domain_char};
    use crate::steps;

    /// The question asked first of ASCII letters and digits changes no answer.
    #[test]
    fn domain_characters() {
        use unicode_categories::UnicodeCategories;
        for ch in char::MIN..=char::MAX {
            let expected =
                matches!(ch, '_' | '.' | '-') || !(ch.is_whitespace() || ch.is_punctuation());
            assert_eq!(is_domain_char(ch), expected, "{ch:?}");
        }
    }

    /// The parentheses of a link are counted once, however many `)` follow it.
    #[rstest]
    #[case::only_closing("http://a.b", ")", 0)]
    #[case::other_ends_between("http://a.b", ").", 0)]
    #[case::entities_between("http://a.b", ")&amp;", 0)]
    #[case::some_are_opened("http://a.b/(((", ")", 3)]
    fn trailing_parens_are_counted_once(
        #[case] link: &str,
        #[case] unit: &str,
        #[case] kept: usize,
    ) {
        let text = format!("{link}{}", unit.repeat(10_000));
        let counted = steps::of(|| {
            assert_eq!(
                autolink_delim(text.as_bytes(), text.len()),
                link.len() + kept
            );
        });
        assert!(
            counted <= text.len(),
            "{counted} bytes counted for {}",
            text.len()
        );
    }

    /// What is cut off the end of a link.
    #[rstest]
    #[case("http://a.b/(c)", "http://a.b/(c)")]
    #[case("http://a.b/(c))", "http://a.b/(c)")]
    #[case("http://a.b/(c).)", "http://a.b/(c)")]
    #[case("http://a.b/(c)&copy;)", "http://a.b/(c)")]
    #[case("http://a.b/)(c))", "http://a.b/)(c")]
    #[case("http://a.b/((c)", "http://a.b/((c)")]
    #[case("http://a.b/(c)<)))", "http://a.b/(c)")]
    #[case("http://a.b);)", "http://a.b")]
    fn delimiters_are_cut(#[case] text: &str, #[case] link: &str) {
        assert_eq!(autolink_delim(text.as_bytes(), text.len()), link.len());
    }
}
