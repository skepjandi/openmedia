//! The `mailto:`, `tel:` and `sms:` links a page asks for. A link is parsed and checked here, and the
//! address handed to the system app is rebuilt from the checked parts, so the confirm dialog shows
//! exactly what will open. Every other scheme is refused.

use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use serde::Serialize;
use url::Url;

/// The longest link handed over. A longer one is refused, not cut.
const MAX_LENGTH: usize = 8 * 1024;
/// Most addresses one mail link may name across `to`, `cc` and `bcc`.
const MAX_ADDRESSES: usize = 50;
const MIN_DIGITS: usize = 3;
const MAX_DIGITS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Mail,
    Phone,
    Sms,
}

/// A link the system app can take, with each part checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemLink {
    pub kind: Kind,
    /// The addresses of a mail link, or the one number of a phone or text link.
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    /// The message text of a mail or text link.
    pub body: String,
    /// The link rebuilt from the parts above. This is the address the system app is given.
    pub url: String,
}

/// The checked link for `raw`, or `None` when it is not a `mailto:`, `tel:` or `sms:` link this app
/// hands over: other schemes, fragments, authorities, unknown query keys and any control character.
pub fn parse(raw: &str) -> Option<SystemLink> {
    if raw.len() > MAX_LENGTH || raw.chars().any(char::is_control) {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    if url.has_authority() || url.fragment().is_some() {
        return None;
    }
    match url.scheme() {
        "mailto" => mail(&url),
        "tel" => phone(&url, Kind::Phone),
        "sms" => phone(&url, Kind::Sms),
        _ => None,
    }
}

fn mail(url: &Url) -> Option<SystemLink> {
    let mut to = addresses(&percent_decode_str(url.path()).decode_utf8().ok()?)?;
    let (mut cc, mut bcc) = (Vec::new(), Vec::new());
    let (mut subject, mut body) = (String::new(), String::new());
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "to" => to.extend(addresses(&value)?),
            "cc" => cc.extend(addresses(&value)?),
            "bcc" => bcc.extend(addresses(&value)?),
            "subject" => subject = plain(&value)?,
            "body" => body = text(&value)?,
            _ => return None,
        }
    }
    if to.len() + cc.len() + bcc.len() > MAX_ADDRESSES {
        return None;
    }
    let mut params = Vec::new();
    if !cc.is_empty() {
        params.push(format!("cc={}", cc.join(",")));
    }
    if !bcc.is_empty() {
        params.push(format!("bcc={}", bcc.join(",")));
    }
    if !subject.is_empty() {
        params.push(format!("subject={}", encode(&subject)));
    }
    if !body.is_empty() {
        params.push(format!("body={}", encode(&body)));
    }
    let mut url = format!("mailto:{}", to.join(","));
    if !params.is_empty() {
        url.push('?');
        url.push_str(&params.join("&"));
    }
    Some(SystemLink {
        kind: Kind::Mail,
        to,
        cc,
        bcc,
        subject,
        body,
        url,
    })
}

fn phone(url: &Url, kind: Kind) -> Option<SystemLink> {
    let raw = percent_decode_str(url.path()).decode_utf8().ok()?;
    let mut number = String::new();
    for c in raw.chars() {
        match c {
            '0'..='9' | '*' | '#' => number.push(c),
            '+' if number.is_empty() => number.push('+'),
            ' ' | '-' | '.' | '(' | ')' => {}
            _ => return None,
        }
    }
    let digits = number.chars().filter(char::is_ascii_digit).count();
    if !(MIN_DIGITS..=MAX_DIGITS).contains(&digits) {
        return None;
    }
    let mut body = String::new();
    for (key, value) in url.query_pairs() {
        match (kind, key.as_ref()) {
            (Kind::Sms, "body") => body = text(&value)?,
            _ => return None,
        }
    }
    let url = match kind {
        Kind::Sms if !body.is_empty() => format!("sms:{number}?body={}", encode(&body)),
        Kind::Sms => format!("sms:{number}"),
        _ => format!("tel:{number}"),
    };
    Some(SystemLink {
        kind,
        to: vec![number],
        cc: Vec::new(),
        bcc: Vec::new(),
        subject: String::new(),
        body,
        url,
    })
}

/// A comma-separated list of addresses. Empty entries are skipped; any other one must be an address.
fn addresses(list: &str) -> Option<Vec<String>> {
    list.split(',')
        .filter(|entry| !entry.is_empty())
        .map(|entry| address_ok(entry).then(|| entry.to_owned()))
        .collect()
}

/// `local@domain` with the characters an address needs and none that would end the URL's part, so
/// the rebuilt link keeps its shape.
fn address_ok(address: &str) -> bool {
    let Some((local, domain)) = address.split_once('@') else {
        return false;
    };
    let local_ok = !local.is_empty()
        && local.len() <= 64
        && local
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._+-'".contains(&b));
    let domain_ok = domain.len() <= 253
        && domain.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        });
    local_ok && domain_ok
}

/// A value that is one line of text: no control characters at all.
fn plain(value: &str) -> Option<String> {
    (!value.chars().any(char::is_control)).then(|| value.to_owned())
}

/// A value that may run over several lines: only tabs and line breaks are allowed as controls.
fn text(value: &str) -> Option<String> {
    value
        .chars()
        .all(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r'))
        .then(|| value.to_owned())
}

fn encode(value: &str) -> String {
    utf8_percent_encode(value, NON_ALPHANUMERIC).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url_of(raw: &str) -> Option<String> {
        parse(raw).map(|link| link.url)
    }

    #[test]
    fn accepts_mail_phone_and_text_links() {
        assert_eq!(
            url_of("mailto:Ann.Lee+news@example.com").as_deref(),
            Some("mailto:Ann.Lee+news@example.com")
        );
        assert_eq!(
            url_of("tel:+1%20(555)%20010-0100").as_deref(),
            Some("tel:+15550100100")
        );
        assert_eq!(
            url_of("sms:+15550100100").as_deref(),
            Some("sms:+15550100100")
        );
        assert_eq!(
            url_of("sms:+15550100100?body=Hi%20there").as_deref(),
            Some("sms:+15550100100?body=Hi%20there")
        );
    }

    #[test]
    fn mail_parts_are_read_and_rebuilt() {
        let link = parse(
            "mailto:a@example.com,b@example.org?cc=c@example.net&subject=Hello%20there&body=Line%201%0ALine%202",
        )
        .unwrap();
        assert_eq!(link.kind, Kind::Mail);
        assert_eq!(link.to, ["a@example.com", "b@example.org"]);
        assert_eq!(link.cc, ["c@example.net"]);
        assert!(link.bcc.is_empty());
        assert_eq!(link.subject, "Hello there");
        assert_eq!(link.body, "Line 1\nLine 2");
        assert_eq!(
            link.url,
            "mailto:a@example.com,b@example.org?cc=c@example.net&subject=Hello%20there&body=Line%201%0ALine%202"
        );
    }

    #[test]
    fn mail_with_to_key_and_no_path_address_is_read() {
        let link = parse("mailto:?to=a@example.com").unwrap();
        assert_eq!(link.to, ["a@example.com"]);
    }

    #[test]
    fn refuses_other_schemes() {
        for raw in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "intent://example.com#Intent;end",
            "market://details?id=app",
            "itms-apps://apps.apple.com/app/id1",
            "data:text/html,hi",
            "https://example.com/mailto:a@example.com",
            "myapp://open",
        ] {
            assert_eq!(parse(raw), None, "{raw}");
        }
    }

    #[test]
    fn refuses_bad_addresses_numbers_and_keys() {
        for raw in [
            "mailto:a@example.com?subject=x&attach=/etc/passwd",
            "mailto:a@example.com?bcc=b%40example.com%3Fbody%3Dx",
            "mailto:not-an-address",
            "mailto:a@-bad-.example.com",
            "mailto://a@example.com",
            "tel:12",
            "tel:+1555abc",
            "tel:+1555;phone-context=example.com",
            "tel:+1555010%200100#fragment",
            "sms:+15550100100?subject=x",
            "tel:+1555?body=x",
        ] {
            assert_eq!(parse(raw), None, "{raw}");
        }
    }

    #[test]
    fn refuses_control_characters_and_oversize_links() {
        assert_eq!(parse("mailto:a@example.com?subject=a%0Ab"), None);
        assert_eq!(parse("mailto:a@example.com\n"), None);
        assert_eq!(parse("mailto:a@example.com?body=x\u{7}"), None);
        let long = format!("mailto:a@example.com?body={}", "x".repeat(MAX_LENGTH));
        assert_eq!(parse(&long), None);
    }

    #[test]
    fn refuses_too_many_addresses() {
        let many = (0..=MAX_ADDRESSES)
            .map(|i| format!("u{i}@example.com"))
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(parse(&format!("mailto:{many}")), None);
    }
}
