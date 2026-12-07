//! Telling "the site is keeping automated readers out" from "the page changed". A challenge page,
//! a firewall refusal or a rate limit comes back as ordinary HTML, so without this a blocked run
//! reads as "found 0 items" or "the page layout may have changed". Detection only looks at things
//! the protection says about itself (a response header, a block code, a challenge page's own
//! markup); it never tries to get past anything.

use std::fmt;

use reqwest::header::HeaderMap;

/// Challenge and block pages are small; a larger answer is the site itself.
pub const PAGE_SCAN_MAX: usize = 200 << 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vendor {
    Cloudflare,
    Akamai,
    DataDome,
    Imperva,
    Human,
    AwsWaf,
    Vercel,
    Sucuri,
    Anubis,
    Unknown,
}

impl Vendor {
    fn name(self) -> &'static str {
        match self {
            Self::Cloudflare => "Cloudflare",
            Self::Akamai => "Akamai",
            Self::DataDome => "DataDome",
            Self::Imperva => "Imperva",
            Self::Human => "HUMAN Security",
            Self::AwsWaf => "AWS WAF",
            Self::Vercel => "Vercel",
            Self::Sucuri => "Sucuri",
            Self::Anubis => "Anubis",
            Self::Unknown => "The site",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A browser check or captcha shown instead of the page.
    Challenge,
    /// Too many requests: the site asked this device to slow down.
    RateLimited,
    /// The request was refused outright.
    Denied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub vendor: Vendor,
    pub kind: Kind,
    /// The page was read through the app's own browser, so the check still stood after it ran.
    pub rendered: bool,
}

impl Block {
    const fn new(vendor: Vendor, kind: Kind) -> Self {
        Self {
            vendor,
            kind,
            rendered: false,
        }
    }

    pub const fn rendered(self) -> Self {
        Self {
            rendered: true,
            ..self
        }
    }
}

impl fmt::Display for Block {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let who = self.vendor.name();
        match (self.kind, self.rendered) {
            (Kind::Challenge, false) => write!(
                formatter,
                "{who} showed a browser check instead of the page. A plain read cannot pass it; a rendered read (a `render` step) can, after the site was opened once in a tab of this profile."
            ),
            (Kind::Challenge, true) => write!(
                formatter,
                "{who} showed a browser check that did not clear. Open the site once in a tab of this profile, pass the check, then retry."
            ),
            (Kind::RateLimited, _) => write!(
                formatter,
                "{who} is limiting how fast this device may read it. The collector backed off and will try again at its next run; a longer source.delayMs helps."
            ),
            (Kind::Denied, _) => write!(
                formatter,
                "{who} refused the request: it does not allow automated reads from this address. Nothing was retrieved."
            ),
        }
    }
}

impl Block {
    /// True when the answer names a protection or a rate limit, so retrying the same request is
    /// pointless; a bare 403 may be an ordinary "not for you" page and is not certain.
    pub fn is_certain(&self) -> bool {
        self.vendor != Vendor::Unknown || self.kind == Kind::RateLimited
    }
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

fn header_is(headers: &HeaderMap, name: &str, values: &[&str]) -> bool {
    header(headers, name).is_some_and(|value| {
        values
            .iter()
            .any(|expected| value.trim().eq_ignore_ascii_case(expected))
    })
}

/// Classifies an HTTP answer that was not a success (or any answer whose headers name a
/// mitigation). `body` is the start of the body.
pub fn detect_response(status: u16, headers: &HeaderMap, body: &str) -> Option<Block> {
    if header_is(headers, "cf-mitigated", &["challenge"]) {
        return Some(Block::new(Vendor::Cloudflare, Kind::Challenge));
    }
    if header_is(headers, "x-vercel-mitigated", &["challenge"]) {
        return Some(Block::new(Vendor::Vercel, Kind::Challenge));
    }
    if header_is(headers, "x-vercel-mitigated", &["deny"]) {
        return Some(Block::new(Vendor::Vercel, Kind::Denied));
    }
    if header_is(headers, "x-amzn-waf-action", &["challenge", "captcha"]) {
        return Some(Block::new(Vendor::AwsWaf, Kind::Challenge));
    }
    if status < 400 {
        return None;
    }
    let lower = body.to_ascii_lowercase();
    if let Some(block) = marked(&lower, false) {
        return Some(block);
    }
    if header(headers, "x-datadome").is_some() || header(headers, "x-dd-b").is_some() {
        return Some(Block::new(Vendor::DataDome, Kind::Challenge));
    }
    match status {
        429 => Some(Block::new(Vendor::Unknown, Kind::RateLimited)),
        403 => Some(Block::new(Vendor::Unknown, Kind::Denied)),
        _ => None,
    }
}

/// Classifies a page that answered 200: only a challenge's own markup counts, because a real page
/// may mention a captcha.
pub fn detect_page(body: &str) -> Option<Block> {
    if body.len() > PAGE_SCAN_MAX {
        return None;
    }
    marked(&body.to_ascii_lowercase(), true)
}

/// `strict` keeps only markers that appear on a challenge page and nowhere else.
fn marked(lower: &str, strict: bool) -> Option<Block> {
    let has = |needle: &str| lower.contains(needle);
    if has("<title>just a moment") || has("_cf_chl_opt") || has("cf-chl-widget") {
        return Some(Block::new(Vendor::Cloudflare, Kind::Challenge));
    }
    if has("making sure you&#39;re not a bot")
        || has("making sure you're not a bot")
        || has("protected by <a href=\"https://github.com/techarohq/anubis")
    {
        return Some(Block::new(Vendor::Anubis, Kind::Challenge));
    }
    if has("captcha-delivery.com") {
        return Some(Block::new(Vendor::DataDome, Kind::Challenge));
    }
    if has("px-captcha") {
        return Some(Block::new(Vendor::Human, Kind::Challenge));
    }
    if has("incapsula incident id") {
        return Some(Block::new(Vendor::Imperva, Kind::Denied));
    }
    if strict {
        return None;
    }
    if has("_incapsula_resource") {
        return Some(Block::new(Vendor::Imperva, Kind::Challenge));
    }
    if has("press &amp; hold") || has("press & hold") {
        return Some(Block::new(Vendor::Human, Kind::Challenge));
    }
    if has("cloudflare") {
        if let Some(block) = cloudflare_code(lower) {
            return Some(block);
        }
        if has("sorry, you have been blocked") {
            return Some(Block::new(Vendor::Cloudflare, Kind::Denied));
        }
        if has("attention required") && has("security check") {
            return Some(Block::new(Vendor::Cloudflare, Kind::Challenge));
        }
    }
    if has("sucuri website firewall") {
        return Some(Block::new(Vendor::Sucuri, Kind::Denied));
    }
    if has("reference #") && has("access denied") && (has("akamai") || has("edgesuite.net")) {
        return Some(Block::new(Vendor::Akamai, Kind::Denied));
    }
    if has("g-recaptcha")
        || has("h-captcha")
        || has("hcaptcha")
        || has("verify you are human")
        || has("are you a robot")
        || has("unusual traffic from your")
    {
        return Some(Block::new(Vendor::Unknown, Kind::Challenge));
    }
    None
}

/// Cloudflare's own refusals: `error code: 1020` as text, `Error 1020` on its HTML page.
fn cloudflare_code(lower: &str) -> Option<Block> {
    ["error code: ", "error "].iter().find_map(|prefix| {
        lower.match_indices(prefix).find_map(|(at, _)| {
            let digits: String = lower[at + prefix.len()..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            match digits.as_str() {
                "1015" => Some(Block::new(Vendor::Cloudflare, Kind::RateLimited)),
                "1005" | "1006" | "1007" | "1008" | "1009" | "1010" | "1012" | "1020" => {
                    Some(Block::new(Vendor::Cloudflare, Kind::Denied))
                }
                _ => None,
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use reqwest::header::{HeaderName, HeaderValue};

    use super::*;

    fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.insert(
                HeaderName::from_bytes(name.as_bytes()).unwrap(),
                HeaderValue::from_str(value).unwrap(),
            );
        }
        map
    }

    fn block(status: u16, pairs: &[(&str, &str)], body: &str) -> Option<(Vendor, Kind)> {
        detect_response(status, &headers(pairs), body).map(|found| (found.vendor, found.kind))
    }

    #[test]
    fn cloudflare_names_its_own_challenge_in_a_header() {
        assert_eq!(
            block(403, &[("cf-mitigated", "challenge")], "<html></html>"),
            Some((Vendor::Cloudflare, Kind::Challenge))
        );
        assert_eq!(
            block(200, &[("cf-mitigated", "challenge")], ""),
            Some((Vendor::Cloudflare, Kind::Challenge))
        );
    }

    #[test]
    fn cloudflare_block_codes_map_to_refused_or_rate_limited() {
        let page = |code: &str| {
            format!(
                "<title>Attention Required! | Cloudflare</title><span>Error {code}</span> Cloudflare Ray ID"
            )
        };
        assert_eq!(
            block(403, &[], &page("1020")),
            Some((Vendor::Cloudflare, Kind::Denied))
        );
        assert_eq!(
            block(403, &[], &page("1010")),
            Some((Vendor::Cloudflare, Kind::Denied))
        );
        assert_eq!(
            block(429, &[], &page("1015")),
            Some((Vendor::Cloudflare, Kind::RateLimited))
        );
        assert_eq!(
            block(403, &[], "error code: 1020 cloudflare"),
            Some((Vendor::Cloudflare, Kind::Denied))
        );
    }

    #[test]
    fn a_just_a_moment_page_is_a_challenge_even_with_a_200() {
        let page = "<html><head><title>Just a moment...</title></head><body><script>window._cf_chl_opt={cType:'managed'}</script></body></html>";
        assert_eq!(
            detect_page(page).map(|found| (found.vendor, found.kind)),
            Some((Vendor::Cloudflare, Kind::Challenge))
        );
    }

    #[test]
    fn other_protections_are_named_by_their_own_markup() {
        assert_eq!(
            block(
                403,
                &[],
                "<iframe src=\"https://geo.captcha-delivery.com/captcha/\">"
            ),
            Some((Vendor::DataDome, Kind::Challenge))
        );
        assert_eq!(
            block(403, &[], "<div id=\"px-captcha\"></div>"),
            Some((Vendor::Human, Kind::Challenge))
        );
        assert_eq!(
            block(403, &[], "Request unsuccessful. Incapsula incident ID: 1-2"),
            Some((Vendor::Imperva, Kind::Denied))
        );
        assert_eq!(
            block(
                403,
                &[],
                "<h1>Access Denied</h1> You don't have permission. Reference #18.abc https://errors.edgesuite.net/18"
            ),
            Some((Vendor::Akamai, Kind::Denied))
        );
        assert_eq!(
            block(405, &[("x-amzn-waf-action", "captcha")], ""),
            Some((Vendor::AwsWaf, Kind::Challenge))
        );
        assert_eq!(
            block(403, &[("x-vercel-mitigated", "challenge")], ""),
            Some((Vendor::Vercel, Kind::Challenge))
        );
        assert_eq!(
            detect_page("<h1>Making sure you&#39;re not a bot!</h1>")
                .map(|found| (found.vendor, found.kind)),
            Some((Vendor::Anubis, Kind::Challenge))
        );
    }

    #[test]
    fn a_bare_429_is_a_rate_limit_and_a_bare_403_is_an_uncertain_refusal() {
        let limited = detect_response(429, &HeaderMap::new(), "slow down").unwrap();
        assert_eq!(limited.kind, Kind::RateLimited);
        assert!(limited.is_certain());
        let refused = detect_response(403, &HeaderMap::new(), "forbidden").unwrap();
        assert_eq!(refused.kind, Kind::Denied);
        assert!(!refused.is_certain());
    }

    #[test]
    fn ordinary_answers_are_not_blocks() {
        assert_eq!(block(404, &[], "<h1>Not found</h1>"), None);
        assert_eq!(block(500, &[], "oops"), None);
        assert_eq!(block(503, &[], "maintenance"), None);
        assert_eq!(
            detect_page("<html><body><ul><li>item</li></ul></body></html>"),
            None
        );
    }

    #[test]
    fn a_real_page_that_mentions_a_captcha_is_not_a_block() {
        let login = "<form><div class=\"g-recaptcha\"></div></form><script src=\"/cdn-cgi/challenge-platform/scripts/jsd/main.js\"></script>";
        assert_eq!(detect_page(login), None);
        let large = format!("{}<title>Just a moment</title>", "x".repeat(PAGE_SCAN_MAX));
        assert_eq!(detect_page(&large), None);
    }

    #[test]
    fn the_client_tags_of_protected_sites_are_not_challenges() {
        let datadome = "<script>window.ddjskey='ABC';window.ddoptions={};</script><script src=\"https://js.datadome.co/tags.js\"></script><p>Products</p>";
        let imperva = "<script src=\"/_Incapsula_Resource?SWJIYLWA=719d34d31c8e3a6e6fffd425f7e032f3\"></script><h1>Shop</h1>";
        let product = "<h2>Press &amp; Hold grip tape</h2><p>Press & hold to pair</p>";
        for page in [datadome, imperva, product] {
            assert_eq!(detect_page(page), None, "{page}");
        }
        assert_eq!(
            block(403, &[], imperva),
            Some((Vendor::Imperva, Kind::Challenge))
        );
    }

    #[test]
    fn messages_name_the_protection_and_never_echo_the_answer() {
        let challenge = Block::new(Vendor::Cloudflare, Kind::Challenge).to_string();
        assert!(challenge.starts_with("Cloudflare showed a browser check"));
        assert!(challenge.contains("`render`"));
        assert!(
            Block::new(Vendor::Cloudflare, Kind::Challenge)
                .rendered()
                .to_string()
                .contains("did not clear")
        );
        assert!(
            Block::new(Vendor::Unknown, Kind::Denied)
                .to_string()
                .starts_with("The site refused")
        );
        assert!(challenge.len() < 300);
    }
}
