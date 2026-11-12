//! Links for `open_url`. The client takes a link that `java.net.URI` parses
//! and that has an http or https scheme (`ExtraCodecs.UNTRUSTED_URI`,
//! `Util.parseAndValidateUntrustedUri`); anything else in a text component
//! disconnects the player. The rule here is narrower, so a link it lets through
//! never depends on a corner of `java.net.URI`: `tests/data/uri-corpus.txt`
//! holds the verdicts of a real JDK, and every link accepted here is accepted
//! there.

/// Whether a link may go to the client: `http://` or `https://`, a host of
/// letters, digits, `-` and `.` with an optional port, then only ASCII
/// characters from [`allowed`], at most one `#` and `%` only before two hex
/// digits. Square brackets (IPv6 hosts) and every other character, letters
/// outside ASCII too, keep the link as plain text.
pub fn accepted(link: &str) -> bool {
    let Some(rest) = link.strip_prefix("https://").or_else(|| link.strip_prefix("http://")) else {
        return false;
    };
    let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    host_and_port(authority) && tail.chars().all(allowed) && tail.matches('#').count() <= 1 && escapes(tail)
}

fn host_and_port(authority: &str) -> bool {
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (authority, None),
    };
    host.bytes().any(|b| b.is_ascii_alphanumeric())
        && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        && port.is_none_or(|p| (1..=5).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
}

/// ASCII that `java.net.URI` takes in a path, a query and a fragment
/// (unreserved, reserved, `%`), without `[` and `]`.
fn allowed(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-._~!*'();/?:@&=+$,%#".contains(c)
}

/// Every `%` starts an escape with two hex digits.
fn escapes(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.iter().enumerate().all(|(i, &b)| {
        b != b'%'
            || (bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
                && bytes.get(i + 2).is_some_and(u8::is_ascii_hexdigit))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `tests/data/uri-corpus.txt`: links with the verdict of a real JDK
    /// (`tools/uri-corpus/U.java`).
    fn corpus() -> Vec<(bool, String)> {
        include_str!("../../tests/data/uri-corpus.txt")
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(verdict, link)| (verdict == "accept", unescape(link)))
            .collect()
    }

    fn unescape(link: &str) -> String {
        let units: Vec<u16> = link.encode_utf16().collect();
        let mut out = Vec::new();
        let mut i = 0;
        while let Some(&u) = units.get(i) {
            let hex = units.get(i + 2..i + 6).and_then(|h| String::from_utf16(h).ok());
            match hex.and_then(|h| u16::from_str_radix(&h, 16).ok()) {
                Some(code) if u == u16::from(b'\\') && units.get(i + 1) == Some(&u16::from(b'u')) => {
                    out.push(code);
                    i += 6;
                }
                _ => {
                    out.push(u);
                    i += 1;
                }
            }
        }
        String::from_utf16_lossy(&out)
    }

    #[test]
    fn accepted_links_are_accepted_by_java() {
        let corpus = corpus();
        assert!(corpus.len() > 600);
        for (java, link) in &corpus {
            assert!(!accepted(link) || *java, "accepted here, refused by the client: {link:?}");
        }
        // The rule is narrow, not empty: ordinary links still work.
        let ours = corpus.iter().filter(|(_, link)| accepted(link)).count();
        assert!(ours > 300, "{ours}");
        for link in ["https://example.com", "http://example.com:8080/a?b=c#d", "https://example.com/?a=1&b=%20"] {
            assert!(accepted(link), "{link}");
        }
    }
}
