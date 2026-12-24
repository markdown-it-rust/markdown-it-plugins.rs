use std::str;

use crate::utils::{autolink_delim, check_domain, extend_link};

/// Match a URL link starting with protocol `http`/`https`,
/// from the start of the string.
/// Return the link and the number of chars to skip.
pub fn match_http(contents: &[u8]) -> Option<(String, usize)> {
    let prefix_len: usize;
    if contents.starts_with(b"http://") {
        prefix_len = 7;
    } else if contents.starts_with(b"https://") {
        prefix_len = 8;
    } else {
        return None;
    }

    let mut link_end = match check_domain(&contents[prefix_len..], true) {
        None => return None,
        Some(link_end) => link_end,
    };

    link_end = autolink_delim(contents, extend_link(contents, link_end));

    let url = str::from_utf8(&contents[..link_end]).unwrap().to_string();
    let skip_len = url.chars().count();
    Some((url, skip_len))
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::match_http;
    use crate::steps;

    /// Only an ASCII space, tab or line end ends a link.
    #[rstest]
    #[case(" ", true)]
    #[case("\t", true)]
    #[case("\r", true)]
    #[case("\n", true)]
    #[case("\u{b}", false)]
    #[case("\u{c}", false)]
    #[case("\u{85}", false)]
    #[case("\u{a0}", false)]
    #[case("\u{2003}", false)]
    fn whitespace_after_a_link(#[case] space: &str, #[case] ends: bool) {
        let text = format!("http://a.b/c{space}d");
        let link = if ends { "http://a.b/c" } else { &text };
        assert_eq!(
            match_http(text.as_bytes()),
            Some((link.to_string(), link.chars().count()))
        );
    }

    /// Nothing is read past the `<` that ends a link.
    #[test]
    fn a_link_is_read_to_its_end() {
        let text = format!("http://a.b!<{}", "c".repeat(10_000));
        let read = steps::of(|| {
            assert_eq!(
                match_http(text.as_bytes()),
                Some(("http://a.b".to_string(), 10))
            );
        });
        assert!(read <= 12, "{read} bytes read");
    }
}
