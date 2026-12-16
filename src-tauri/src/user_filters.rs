//! The reader's own filter rules ("My filters"). The text is untrusted input: it is pasted or
//! restored from a backup, so it is cut down to the network and element-hiding rules a WebKit
//! content-rule list can express before anything converts it. Scriptlets, redirects, header and
//! body rewrites and procedural cosmetics never get through.

use serde::Serialize;

/// The most text one profile keeps, in bytes. Far above what a hand-written list needs and far
/// below what would stall the conversion.
pub const MAX_BYTES: usize = 256 * 1024;

const MAX_LINE_CHARS: usize = 2_000;

/// Fragments that make a line something other than a plain block or hide rule. Matched against
/// the lower-cased line, so they also refuse a harmless URL that happens to contain one, which is
/// the safe way to be wrong.
const REFUSED: [&str; 31] = [
    "+js(",
    "#%#",
    "#?#",
    "#$#",
    "#$?#",
    "##^",
    "#@^",
    "$$",
    ":has-text(",
    ":-abp-",
    ":xpath(",
    ":matches-css",
    ":matches-path(",
    ":matches-media(",
    ":upward(",
    ":remove(",
    ":style(",
    ":nth-ancestor(",
    ":min-text-length(",
    ":watch-attr(",
    ":others(",
    "redirect=",
    "redirect-rule=",
    "$redirect",
    "csp=",
    "removeparam",
    "replace=",
    "rewrite=",
    "header=",
    "permissions=",
    "$popup",
];

/// What a text became: the lines that stay, and how many were kept and refused. Comments and
/// blank lines count as neither.
#[derive(Debug, PartialEq, Eq)]
pub struct Sanitized {
    pub text: String,
    pub accepted: usize,
    pub refused: usize,
}

/// What the reader is told about a text before or after saving it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Lines that are block or hide rules.
    pub accepted: usize,
    /// Lines left out: scripts, redirects, header changes and procedural rules.
    pub refused: usize,
    /// Rules the browser engine ends up with. A line can make several, or none when it is not a
    /// rule the converter understands.
    pub rules: usize,
}

pub fn sanitize(text: &str) -> Sanitized {
    let mut kept = Vec::new();
    let mut refused = 0;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || is_comment(line) {
            continue;
        }
        if is_allowed(line) {
            kept.push(line);
        } else {
            refused += 1;
        }
    }
    Sanitized {
        accepted: kept.len(),
        text: kept.join("\n"),
        refused,
    }
}

fn is_comment(line: &str) -> bool {
    line.starts_with('!') || (line.starts_with('[') && line.ends_with(']'))
}

fn is_allowed(line: &str) -> bool {
    if line.chars().count() > MAX_LINE_CHARS {
        return false;
    }
    let lower = line.to_lowercase();
    !REFUSED.iter().any(|marker| lower.contains(marker))
}

#[derive(Serialize)]
struct HideRule {
    /// Hosts the rule is limited to; empty means every page.
    d: Vec<String>,
    /// Hosts the rule is switched off on.
    x: Vec<String>,
    s: String,
    /// An exception (`#@#`): the selector is not hidden on the pages it covers.
    e: bool,
}

fn hide_rule(line: &str) -> Option<HideRule> {
    let (hosts, selector, exception) = match line.split_once("#@#") {
        Some((hosts, selector)) if !hosts.contains('#') => (hosts, selector, true),
        _ => {
            let (hosts, selector) = line.split_once("##")?;
            (hosts, selector, false)
        }
    };
    let selector = selector.trim();
    if selector.is_empty() || selector.starts_with('@') {
        return None;
    }
    let mut rule = HideRule {
        d: Vec::new(),
        x: Vec::new(),
        s: selector.to_owned(),
        e: exception,
    };
    for host in hosts.split(',').map(|host| host.trim().to_lowercase()) {
        if host.is_empty() {
            continue;
        }
        let (list, name) = match host.strip_prefix('~') {
            Some(name) => (&mut rule.x, name),
            None => (&mut rule.d, host.as_str()),
        };
        if !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            return None;
        }
        list.push(name.to_owned());
    }
    Some(rule)
}

/// A script that hides the reader's `##` selectors in each frame it runs in, minus the ones a `#@#`
/// line excepts on that page. The lists' own hiding rules do not reach Android, whose blocker reads
/// only the network rules, so this is how `##` lines work there. Each selector goes in as a rule of
/// its own, so one that does not parse, or one trying to close its rule early, is dropped alone and
/// nothing else enters the stylesheet.
pub fn hide_script(text: &str) -> Option<String> {
    let rules: Vec<HideRule> = sanitize(text).text.lines().filter_map(hide_rule).collect();
    if rules.iter().all(|rule| rule.e) {
        return None;
    }
    let json = serde_json::to_string(&rules).ok()?;
    Some(format!(
        "(function(){{var r={json};var h=location.hostname.toLowerCase();\
function m(d){{return h===d||h.endsWith('.'+d)}}\
function on(x){{return!((x.d.length&&!x.d.some(m))||x.x.some(m))}}\
var off={{}},i,x;for(i=0;i<r.length;i++){{x=r[i];if(x.e&&on(x))off[x.s]=1}}\
var s=document.createElement('style');(document.head||document.documentElement).appendChild(s);\
for(i=0;i<r.length;i++){{x=r[i];\
if(x.e||!on(x)||off[x.s])continue;\
try{{s.sheet.insertRule(x.s+'{{display:none!important}}')}}catch(_){{}}}}}})();"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(text: &str) -> Vec<String> {
        sanitize(text)
            .text
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    }

    #[test]
    fn network_blocks_exceptions_and_plain_hides_stay() {
        let text = "||ads.example.com^\n@@||ads.example.com/ok^\nexample.org##.banner\nexample.org#@#.banner\n##.ad";
        let result = sanitize(text);
        assert_eq!(result.accepted, 5);
        assert_eq!(result.refused, 0);
        assert_eq!(kept(text).len(), 5);
    }

    #[test]
    fn scripts_redirects_header_rewrites_and_procedural_rules_are_refused() {
        let text = [
            "example.org##+js(set-constant, x, 1)",
            "example.org#%#window.x=1",
            "example.org#?#div:has(> .a)",
            "example.org#$#body { color: red }",
            "example.org##^script:has-text(ads)",
            "example.org##.a:has-text(Sponsored)",
            "example.org##.a:xpath(//div)",
            "||x.com/a.js$script,redirect=noopjs",
            "||x.com^$redirect-rule=noopjs",
            "||x.com^$csp=script-src 'none'",
            "||x.com/*?utm=$removeparam=utm",
            "||x.com^$replace=/a/b/",
            "||x.com^$header=via:1",
            "||x.com^$popup",
        ]
        .join("\n");
        let result = sanitize(&text);
        assert_eq!(result.accepted, 0, "kept: {:?}", kept(&text));
        assert_eq!(result.refused, 14);
        assert_eq!(result.text, "");
    }

    #[test]
    fn comments_headers_and_blank_lines_count_for_nothing() {
        let result = sanitize("[Adblock Plus 2.0]\n! my rules\n\n   \n||ads.example.com^\n");
        assert_eq!(result.accepted, 1);
        assert_eq!(result.refused, 0);
        assert_eq!(result.text, "||ads.example.com^");
    }

    #[test]
    fn a_line_is_judged_on_its_own_and_case_does_not_hide_it() {
        let result = sanitize(
            "||good.example.com^\nexample.org##+JS(set-constant, a, b)\n||also.example.com^",
        );
        assert_eq!(result.accepted, 2);
        assert_eq!(result.refused, 1);
    }

    #[test]
    fn an_absurdly_long_line_is_refused() {
        let long = format!("||{}.example.com^", "a".repeat(MAX_LINE_CHARS));
        let result = sanitize(&long);
        assert_eq!((result.accepted, result.refused), (0, 1));
    }

    #[test]
    fn hide_script_carries_only_plain_hide_lines() {
        let script = hide_script(
            "||ads.example.com^\nexample.org##.banner\n##.ad\nexample.org#@#.banner\nexample.org##+js(x)",
        )
        .expect("two hide lines");
        assert!(script.contains(r#""s":".banner""#));
        assert!(script.contains(r#""s":".ad""#));
        assert!(!script.contains("ads.example.com"));
        assert!(!script.contains("js("));
    }

    #[test]
    fn hide_script_is_absent_without_hide_lines() {
        assert!(hide_script("||ads.example.com^\n").is_none());
        assert!(hide_script("").is_none());
    }

    #[test]
    fn hide_rules_scope_by_host_and_refuse_at_rules_and_odd_hosts() {
        let rule = hide_rule("a.com,~b.a.com##.x").expect("rule");
        assert_eq!(
            (rule.d, rule.x),
            (vec!["a.com".into()], vec!["b.a.com".into()])
        );
        assert!(hide_rule("##@import url(//evil.test/x.css)").is_none());
        assert!(hide_rule("||x.com/a##b").is_none());
    }

    #[test]
    fn hide_script_is_valid_javascript() {
        let script = hide_script("example.org,~a.example.org##div[data-x=\"}\"]").expect("rule");
        let checked = std::process::Command::new("node")
            .args(["--check", "-"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                use std::io::Write;
                child
                    .stdin
                    .take()
                    .expect("piped stdin")
                    .write_all(script.as_bytes())?;
                child.wait()
            });
        if let Ok(status) = checked {
            assert!(status.success());
        }
    }

    /// Runs the script the way a page would see it and returns the selectors it inserted, or
    /// `None` when `node` is not installed.
    fn inserted_on(host: &str, script: &str) -> Option<Vec<String>> {
        let harness = format!(
            "globalThis.location={{hostname:{host:?}}};const out=[];\
globalThis.document={{createElement:()=>({{sheet:{{insertRule:(r)=>out.push(r.replace('{{display:none!important}}',''))}}}}),\
documentElement:{{appendChild(){{}}}}}};{script}\nconsole.log(JSON.stringify(out));"
        );
        let output = std::process::Command::new("node")
            .args(["-e", &harness])
            .output()
            .ok()?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).ok()
    }

    #[test]
    fn hide_script_scopes_by_host_and_honours_exceptions() {
        let script = hide_script(
            "##.ad\n##.promo\nexample.org#@#.ad\nshop.test##.only-shop\n~news.test##.not-news\nnews.test#@#.missing",
        )
        .expect("rules");
        let Some(on_example) = inserted_on("example.org", &script) else {
            return;
        };
        assert_eq!(
            on_example,
            [".promo", ".not-news"],
            "the exception lifts .ad here"
        );
        assert_eq!(
            inserted_on("www.example.org", &script).expect("node"),
            [".promo", ".not-news"],
            "a subdomain is covered like its parent"
        );
        assert_eq!(
            inserted_on("other.net", &script).expect("node"),
            [".ad", ".promo", ".not-news"]
        );
        assert_eq!(
            inserted_on("shop.test", &script).expect("node"),
            [".ad", ".promo", ".only-shop", ".not-news"]
        );
        assert_eq!(
            inserted_on("news.test", &script).expect("node"),
            [".ad", ".promo"],
            "~news.test leaves news.test out, and an exception for a selector nothing hides is harmless"
        );
    }

    #[test]
    fn hide_script_is_absent_when_only_exceptions_are_given() {
        assert!(hide_script("example.org#@#.ad").is_none());
    }
}
