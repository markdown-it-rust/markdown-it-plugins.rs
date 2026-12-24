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
    use super::match_http;
    use crate::steps;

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
