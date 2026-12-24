use crate::utils::{autolink_delim, check_domain, extend_link, is_domain_char};
use std::str;

/// Match a `www` link from the start of the string.
/// Return the link and the number of chars to skip.
pub fn match_www(contents: &[u8]) -> Option<(String, usize)> {
    if !contents.starts_with(b"www.") {
        return None;
    }

    let mut link_end = match check_domain(&contents[4..], false) {
        None => return None,
        Some(link_end) => link_end,
    };

    link_end = autolink_delim(contents, extend_link(contents, link_end));

    let text = str::from_utf8(&contents[..link_end]).unwrap();
    let skip_len = text.chars().count();
    let url = format!("http://{}", text);

    Some((url, skip_len))
}

/// Matches the `www` links of one text, from any position in it.
///
/// [`WwwMatcher::match_at`] gives the result of [`match_www`] on the text from there.
/// Going through a text with it, and past each link that it finds, takes linear time,
/// where [`match_www`] can take quadratic time:
/// whether a `www.` starts a link depends on the end of its domain name,
/// and many can stand in one name (`_www.a_www.a_www.a…`), which [`match_www`] reads again for each.
///
/// ```rust
/// use gfm_autolinks::www::WwwMatcher;
///
/// let mut matcher = WwwMatcher::new("www.a.b or *www.c.d*");
/// assert_eq!(matcher.match_at(0), Some(("http://www.a.b".to_string(), 7)));
/// assert_eq!(matcher.match_at(12), Some(("http://www.c.d".to_string(), 7)));
/// assert_eq!(matcher.match_at(1), None);
/// ```
#[derive(Debug, Clone)]
pub struct WwwMatcher<'a> {
    contents: &'a str,
    /// The last domain name read.
    domain: Option<WwwDomain>,
}

impl<'a> WwwMatcher<'a> {
    /// A matcher for the `www` links of `contents`. Nothing is read until the first match.
    pub fn new(contents: &'a str) -> Self {
        Self {
            contents,
            domain: None,
        }
    }

    /// Match a `www` link that starts at byte `pos` of the text
    /// (an invalid position returns `None`).
    /// Return the link and the number of chars to skip.
    /// This is a number of characters, as in [`match_www`]:
    /// in text that is not ASCII, it is not what to add to `pos`.
    ///
    /// Positions can come in any order.
    /// It is fast for ascending ones that go past each link found.
    pub fn match_at(&mut self, pos: usize) -> Option<(String, usize)> {
        if !self.contents.get(pos..)?.starts_with("www.") {
            return None;
        }
        let domain = match &mut self.domain {
            Some(domain) if (domain.start..domain.end).contains(&pos) => domain,
            other => other.insert(WwwDomain::read(self.contents, pos)),
        };
        if !domain.is_valid_from(pos) {
            return None;
        }

        let contents = self.contents.as_bytes();
        let link_end = *domain
            .link_end
            .get_or_insert_with(|| extend_link(contents, domain.end));
        let link_end = pos + autolink_delim(&contents[pos..], link_end - pos);

        let text = &self.contents[pos..link_end];
        Some((format!("http://{}", text), text.chars().count()))
    }
}

/// The domain name of a `www.`, read once for every `www.` in it.
///
/// A `www.` that starts later in the name has the rest of it as its own name:
/// it ends at the same character, and has the same last two labels.
/// What [`check_domain`] asks beyond that is how many dots follow.
#[derive(Debug, Clone)]
struct WwwDomain {
    /// The position of its first `www.`
    start: usize,
    /// The position after its last character
    end: usize,
    /// Whether the text ends with it
    at_text_end: bool,
    /// The position of its last dot
    last_dot: usize,
    /// The position of the eleventh dot from its end
    eleventh_dot: Option<usize>,
    /// Whether one of its last two labels has an underscore
    has_underscore: bool,
    /// Where a link with this name ends, before [`autolink_delim`]; read for the first link only
    link_end: Option<usize>,
}

impl WwwDomain {
    /// Read the name of the `www.` at `start`.
    fn read(contents: &str, start: usize) -> Self {
        let name = &contents[start..];
        let name = &name[..name.find(|c| !is_domain_char(c)).unwrap_or(name.len())];
        #[cfg(test)]
        crate::steps::count(name.len());

        let mut dots = name.rmatch_indices('.').map(|(i, _)| i);
        let last_dot = dots.next().unwrap_or_default();
        let labels = dots.next().unwrap_or(last_dot);
        Self {
            start,
            end: start + name.len(),
            at_text_end: start + name.len() == contents.len(),
            last_dot: start + last_dot,
            eleventh_dot: dots.nth(8).map(|dot| start + dot),
            has_underscore: name[labels..].contains('_'),
            link_end: None,
        }
    }

    /// Whether the `www.` at `pos` has a valid name, by the rules of [`check_domain`].
    fn is_valid_from(&self, pos: usize) -> bool {
        let own_dot = pos + 3;
        // More than ten dots allow an underscore, if the text ends with the name
        let many_dots = self.eleventh_dot.is_some_and(|dot| dot > own_dot);
        self.last_dot > own_dot && (!self.has_underscore || (self.at_text_end && many_dots))
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{match_www, WwwMatcher};
    use crate::steps;

    /// The bytes of the `www.` in a text.
    fn starts(text: &str) -> Vec<usize> {
        text.match_indices("www.").map(|(i, _)| i).collect()
    }

    /// The matcher gives the result of `match_www` from every position, in any order.
    fn assert_same(text: &str) {
        let expected = |pos| match_www(&text.as_bytes()[pos..]);
        let ascending = starts(text);
        let mut matcher = WwwMatcher::new(text);
        for &pos in ascending.iter().chain(ascending.iter().rev()) {
            assert_eq!(matcher.match_at(pos), expected(pos), "{text:?} at {pos}");
        }
        for &pos in &ascending {
            let mut matcher = WwwMatcher::new(text);
            assert_eq!(matcher.match_at(pos), expected(pos), "{text:?} at {pos}");
        }
    }

    /// Every text of a few parts, among them all that end a name, a link or neither.
    #[test]
    fn matcher_is_match_www_from_each_position() {
        let parts = [
            "www.", "_www.", "a", ".", "_", "-", "<", " ", "!", ")", "(", "é", "—", "&b;",
        ];
        for first in 0..parts.len().pow(4) {
            let mut n = first;
            let mut text = String::from("www.");
            for _ in 0..4 {
                text.push_str(parts[n % parts.len()]);
                n /= parts.len();
            }
            assert_same(&text);
        }
    }

    /// More than ten dots allow an underscore in the last two labels, but only at the end of the text.
    #[rstest]
    fn matcher_counts_the_dots_after_each_start(
        #[values(9, 10, 11, 12)] dots: usize,
        #[values("_a", "_a.b", "a.b", "a_")] labels: &str,
        #[values("", " ", "/c", "<")] after: &str,
    ) {
        let name = "a.".repeat(dots);
        assert_same(&format!("www.{name}{labels}{after}"));
        assert_same(&format!("www.a.b_www.{name}{labels}{after}"));
    }

    #[rstest]
    #[case("", 0)]
    #[case("www.a.b", 1)]
    #[case("www.a.b", 7)]
    #[case("www.a.b", 100)]
    #[case("éwww.a.b", 1)] // inside a character
    fn matcher_without_a_start(#[case] text: &str, #[case] pos: usize) {
        assert_eq!(WwwMatcher::new(text).match_at(pos), None);
    }

    /// One name holds many `www.`, and is read once for all of them.
    #[rstest]
    #[case::underscore("_www.a")]
    #[case::cut_underscore("_www.a<")]
    #[case::cut("~www.a<")]
    #[case::cut_no_dot("~www.<")]
    #[case::cut_link("~www.a.b<")]
    #[case::names("_www.a!<")]
    #[case::links("*www.a.b!<")]
    fn matcher_reads_a_name_once(#[case] unit: &str, #[values("", ".a_b", " ", "!c")] end: &str) {
        let text = format!("{}{}", unit.repeat(2_000), end.repeat(2_000));
        let read = steps::of(|| {
            let mut matcher = WwwMatcher::new(&text);
            let mut done = 0;
            for pos in starts(&text) {
                if pos >= done {
                    done = pos + matcher.match_at(pos).map_or(0, |(_, len)| len);
                }
            }
        });
        assert!(
            read <= 2 * text.len(),
            "{read} bytes read of {}",
            text.len()
        );
    }
}
