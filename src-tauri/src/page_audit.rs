//! Page audit: a read-only check of the page in front for low contrast, tiny text, small tap
//! targets, clipped or hidden text, skipped headings, broken images and an empty page.
//!
//! The page script ([`SCRIPT`]) only measures: computed colours and layers, sizes, a few flags and
//! a stable selector per element. It sends no text. The rules live here, in pure functions that
//! run on the measurements. Everything the page returns is hostile data: [`parse_measurements`]
//! reads what it expects, drops what it cannot read, and caps the count. The findings carry fixed
//! English details built from numbers, never page text. The script runs through the plugin's
//! Rust-only `evaluate`, so the page has no channel back to the app.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// The measurement script. Read-only; returns one plain object, which the plugin's `evaluate`
/// serialises. Returning a string here would be serialised twice and fail to parse.
pub const SCRIPT: &str = include_str!("page_audit.js");

/// Highlights one element on the page, or takes the highlight away when the selector is empty.
const HIGHLIGHT: &str = include_str!("page_audit_highlight.js");

/// The most findings a report keeps; `counts` still counts all of them.
pub const MAX_FINDINGS: usize = 50;

/// The most measured elements a report reads from the page.
const MAX_PROBES: usize = 400;

/// The most background layers a single element may carry.
const MAX_LAYERS: usize = 12;

/// The longest selector a finding may carry; the page script drops longer ones.
pub const MAX_SELECTOR_CHARS: usize = 200;

const MIN_TAP_TARGET_PX: f64 = 44.0;
const TINY_TEXT_PX: f64 = 12.0;
const LARGE_TEXT_PX: f64 = 24.0;
const LARGE_BOLD_TEXT_PX: f64 = 18.66;
const LARGE_BOLD_WEIGHT: f64 = 700.0;
const CONTRAST_NORMAL: f64 = 4.5;
const CONTRAST_LARGE: f64 = 3.0;
/// Below this many visible letters, with no media, a page counts as blank.
const BLANK_TEXT_CHARS: u64 = 20;

/// The closed rule set. Each rule id is a fixed string the UI and the assistant can rely on.
pub const RULES: [&str; 8] = [
    "low-contrast",
    "tiny-text",
    "small-tap-target",
    "clipped-text",
    "hidden-text",
    "skipped-heading",
    "broken-image",
    "blank-page",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Finding {
    pub rule: &'static str,
    pub severity: Severity,
    pub selector: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    /// Elements the page script looked at.
    pub scanned: u64,
    /// Whether a limit stopped the scan early, so a missing finding may be on the rest of the page.
    pub truncated: bool,
    /// How many findings each rule has, over the whole scan.
    pub counts: BTreeMap<&'static str, u32>,
    pub total: u32,
    /// The first [`MAX_FINDINGS`] findings, in document order within each rule.
    pub findings: Vec<Finding>,
}

/// One measured element, as the page script sends it. Every field is optional on the wire.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Probe {
    pub selector: String,
    /// Non-space characters of the element's own text. Never the text itself.
    pub text_chars: u64,
    pub color: String,
    /// Background colours from the element outward, stopping at the first opaque one.
    pub backgrounds: Vec<String>,
    pub background_image: bool,
    pub font_size: f64,
    pub font_weight: f64,
    pub width: f64,
    pub height: f64,
    pub hidden: bool,
    pub clipped: bool,
    pub interactive: bool,
    pub inline: bool,
    /// Heading level 1-6, or 0 for anything else.
    pub level: u8,
    pub broken_image: bool,
}

/// What the page script measured.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Measurements {
    pub scanned: u64,
    pub truncated: bool,
    /// Visible non-space characters of text on the whole page.
    pub visible_text_chars: u64,
    /// Rendered media elements: images, video, canvas, SVG, frames.
    pub media: u64,
    pub probes: Vec<Probe>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Rgba {
    r: f64,
    g: f64,
    b: f64,
    a: f64,
}

const WHITE: Rgba = Rgba {
    r: 255.0,
    g: 255.0,
    b: 255.0,
    a: 1.0,
};

/// Reads `rgb()`, `rgba()` and `color(srgb …)` as the browser serialises them. Anything else is
/// `None`, which skips the contrast check for that element rather than guessing a colour.
fn parse_color(text: &str) -> Option<Rgba> {
    let text = text.trim();
    let (body, srgb) = if let Some(rest) = text
        .strip_prefix("rgba(")
        .or_else(|| text.strip_prefix("rgb("))
    {
        (rest.strip_suffix(')')?, false)
    } else {
        (text.strip_prefix("color(srgb ")?.strip_suffix(')')?, true)
    };
    let normalized = body.replace([',', '/'], " ");
    let parts: Vec<&str> = normalized.split_whitespace().collect();
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }
    let channel = |part: &str| -> Option<f64> {
        let (number, percent) = match part.strip_suffix('%') {
            Some(number) => (number, true),
            None => (part, false),
        };
        let value: f64 = number.parse().ok()?;
        let scaled = match (srgb, percent) {
            (true, false) => value * 255.0,
            (true, true) => value * 2.55,
            (false, false) => value,
            (false, true) => value * 2.55,
        };
        Some(scaled.clamp(0.0, 255.0))
    };
    let r = channel(parts[0])?;
    let g = channel(parts[1])?;
    let b = channel(parts[2])?;
    let a = match parts.get(3) {
        None => 1.0,
        Some(part) => {
            let (number, percent) = match part.strip_suffix('%') {
                Some(number) => (number, true),
                None => (*part, false),
            };
            let value: f64 = number.parse().ok()?;
            (if percent { value / 100.0 } else { value }).clamp(0.0, 1.0)
        }
    };
    Some(Rgba { r, g, b, a })
}

/// `top` painted over `below`, in the usual source-over form.
fn over(top: Rgba, below: Rgba) -> Rgba {
    let a = top.a + below.a * (1.0 - top.a);
    if a <= 0.0 {
        return Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
    }
    let mix = |t: f64, b: f64| (t * top.a + b * below.a * (1.0 - top.a)) / a;
    Rgba {
        r: mix(top.r, below.r),
        g: mix(top.g, below.g),
        b: mix(top.b, below.b),
        a,
    }
}

fn luminance(color: Rgba) -> f64 {
    let linear = |channel: f64| {
        let s = channel / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

fn contrast_ratio(a: Rgba, b: Rgba) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Whether text at this size and weight counts as large under WCAG 1.4.3.
fn is_large_text(font_size: f64, font_weight: f64) -> bool {
    font_size >= LARGE_TEXT_PX
        || (font_size >= LARGE_BOLD_TEXT_PX && font_weight >= LARGE_BOLD_WEIGHT)
}

/// The contrast of the text against what is painted behind it, with the page's canvas white when
/// nothing opaque is found. `None` when a colour cannot be read or a background image is involved.
fn text_contrast(probe: &Probe) -> Option<f64> {
    if probe.background_image {
        return None;
    }
    let text = parse_color(&probe.color)?;
    let layers = probe
        .backgrounds
        .iter()
        .take(MAX_LAYERS)
        .map(|layer| parse_color(layer))
        .collect::<Option<Vec<_>>>()?;
    let behind = layers
        .iter()
        .rev()
        .fold(WHITE, |below, layer| over(*layer, below));
    let shown = over(text, behind);
    Some(contrast_ratio(shown, behind))
}

fn finding(rule: &'static str, severity: Severity, selector: &str, detail: String) -> Finding {
    Finding {
        rule,
        severity,
        selector: selector.to_owned(),
        detail,
    }
}

/// Every rule that applies to one measured element, in the order the rules are listed.
fn probe_findings(probe: &Probe) -> Vec<Finding> {
    let mut found = Vec::new();
    let selector = probe.selector.as_str();
    let on_screen = probe.width > 0.0 && probe.height > 0.0;
    let has_text = probe.text_chars > 0;
    if has_text && on_screen && !probe.hidden {
        if let Some(ratio) = text_contrast(probe) {
            let needed = if is_large_text(probe.font_size, probe.font_weight) {
                CONTRAST_LARGE
            } else {
                CONTRAST_NORMAL
            };
            if ratio < needed {
                let severity = if ratio < CONTRAST_LARGE {
                    Severity::High
                } else {
                    Severity::Medium
                };
                found.push(finding(
                    "low-contrast",
                    severity,
                    selector,
                    format!("Contrast {ratio:.1}:1, needs {needed:.1}:1"),
                ));
            }
        }
        if probe.font_size > 0.0 && probe.font_size < TINY_TEXT_PX {
            found.push(finding(
                "tiny-text",
                Severity::Medium,
                selector,
                format!(
                    "Text is {} px, under {} px",
                    probe.font_size.round(),
                    TINY_TEXT_PX
                ),
            ));
        }
        if probe.clipped {
            found.push(finding(
                "clipped-text",
                Severity::Low,
                selector,
                "Text is cut off by its box".to_owned(),
            ));
        }
    }
    if has_text && on_screen && probe.hidden {
        found.push(finding(
            "hidden-text",
            Severity::Low,
            selector,
            "Text is hidden with opacity or visibility".to_owned(),
        ));
    }
    if probe.interactive
        && !probe.inline
        && !probe.hidden
        && on_screen
        && (probe.width < MIN_TAP_TARGET_PX || probe.height < MIN_TAP_TARGET_PX)
    {
        found.push(finding(
            "small-tap-target",
            Severity::Medium,
            selector,
            format!(
                "Target is {} x {} px, under {} px",
                probe.width.round(),
                probe.height.round(),
                MIN_TAP_TARGET_PX
            ),
        ));
    }
    if probe.broken_image {
        found.push(finding(
            "broken-image",
            Severity::Medium,
            selector,
            "Image failed to load".to_owned(),
        ));
    }
    found
}

/// Turns the page's measurements into a report. Pure: the same measurements always give the
/// same report.
pub fn analyze(measurements: &Measurements) -> Report {
    let mut all = Vec::new();
    let mut previous_level = 0u8;
    let mut truncated = measurements.truncated || measurements.probes.len() > MAX_PROBES;
    for probe in measurements.probes.iter().take(MAX_PROBES) {
        if probe.selector.is_empty() || probe.selector.chars().count() > MAX_SELECTOR_CHARS {
            truncated = true;
            continue;
        }
        all.extend(probe_findings(probe));
        if probe.level > 0 && probe.width > 0.0 && !probe.hidden {
            if previous_level > 0 && probe.level > previous_level + 1 {
                all.push(finding(
                    "skipped-heading",
                    Severity::Low,
                    &probe.selector,
                    format!(
                        "Heading level {} follows level {}",
                        probe.level, previous_level
                    ),
                ));
            }
            previous_level = probe.level;
        }
    }
    let blank =
        !truncated && measurements.visible_text_chars < BLANK_TEXT_CHARS && measurements.media == 0;
    if blank {
        all.push(finding(
            "blank-page",
            Severity::High,
            "body",
            "No readable text or media is visible".to_owned(),
        ));
    }
    // Group by rule in the closed order, keeping document order within each rule.
    let mut counts: BTreeMap<&'static str, u32> = BTreeMap::new();
    for rule in RULES {
        counts.insert(rule, 0);
    }
    for item in &all {
        *counts.entry(item.rule).or_insert(0) += 1;
    }
    let mut findings = Vec::new();
    for rule in RULES {
        findings.extend(all.iter().filter(|item| item.rule == rule).cloned());
    }
    let total = u32::try_from(all.len()).unwrap_or(u32::MAX);
    findings.truncate(MAX_FINDINGS);
    Report {
        scanned: measurements.scanned,
        truncated,
        counts,
        total,
        findings,
    }
}

/// Reads the page script's answer. A malformed answer is an error, not an empty report.
pub fn parse_measurements(json: &str) -> Result<Measurements> {
    serde_json::from_str(json).map_err(|_| Error::Connection(MSG_UNREADABLE.to_owned()))
}

const MSG_UNREADABLE: &str = "The page could not be read.";

/// Runs the audit on a page's answer.
pub fn report_from(json: &str) -> Result<Report> {
    Ok(analyze(&parse_measurements(json)?))
}

/// The script that highlights `selector` on the page; an empty selector takes the highlight away.
/// The selector goes in as a JSON string, never as code.
pub fn highlight_script(selector: &str) -> Result<String> {
    if selector.chars().count() > MAX_SELECTOR_CHARS {
        return Err(Error::Connection(MSG_BAD_SELECTOR.to_owned()));
    }
    let json = serde_json::to_string(selector)
        .map_err(|_| Error::Connection(MSG_BAD_SELECTOR.to_owned()))?;
    Ok(format!("({HIGHLIGHT})({json})"))
}

/// Reads the highlight script's answer. Anything other than a known state counts as missing.
pub fn parse_highlight(json: &str) -> &'static str {
    match serde_json::from_str::<String>(json).as_deref() {
        Ok("shown") => "shown",
        Ok("cleared") => "cleared",
        _ => "missing",
    }
}

const MSG_BAD_SELECTOR: &str = "That element cannot be highlighted.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_script_returns_an_object_for_evaluate_to_serialise() {
        assert!(!SCRIPT.contains("JSON.stringify"));
        assert!(parse_measurements("\"{\\\"scanned\\\":1}\"").is_err());
        assert_eq!(parse_measurements(r#"{"scanned":1}"#).unwrap().scanned, 1);
    }

    fn probe(selector: &str) -> Probe {
        Probe {
            selector: selector.to_owned(),
            text_chars: 10,
            color: "rgb(0, 0, 0)".to_owned(),
            backgrounds: vec!["rgb(255, 255, 255)".to_owned()],
            font_size: 16.0,
            font_weight: 400.0,
            width: 100.0,
            height: 20.0,
            ..Probe::default()
        }
    }

    fn measure(probes: Vec<Probe>) -> Measurements {
        Measurements {
            scanned: 10,
            visible_text_chars: 500,
            probes,
            ..Measurements::default()
        }
    }

    fn rules_of(report: &Report) -> Vec<&'static str> {
        report.findings.iter().map(|item| item.rule).collect()
    }

    #[test]
    fn parses_browser_colour_forms() {
        assert_eq!(
            parse_color("rgb(10, 20, 30)"),
            Some(Rgba {
                r: 10.0,
                g: 20.0,
                b: 30.0,
                a: 1.0
            })
        );
        assert_eq!(parse_color("rgba(0, 0, 0, 0.5)").map(|c| c.a), Some(0.5));
        assert_eq!(parse_color("rgb(0 0 0 / 50%)").map(|c| c.a), Some(0.5));
        assert_eq!(parse_color("color(srgb 1 0 0)").map(|c| c.r), Some(255.0));
        assert_eq!(parse_color("transparent"), None);
        assert_eq!(parse_color("rgb(a, b, c)"), None);
    }

    #[test]
    fn black_on_white_is_twenty_one_to_one() {
        let black = parse_color("rgb(0, 0, 0)").unwrap_or(WHITE);
        let ratio = contrast_ratio(black, WHITE);
        assert!((ratio - 21.0).abs() < 0.01, "{ratio}");
    }

    #[test]
    fn translucent_text_is_blended_over_its_background() {
        // Half-transparent black over white is mid-grey, which is well under 4.5:1 on white.
        let probe = Probe {
            color: "rgba(0, 0, 0, 0.5)".to_owned(),
            ..probe("p")
        };
        let ratio = text_contrast(&probe).unwrap_or(0.0);
        assert!(ratio < CONTRAST_NORMAL, "{ratio}");
    }

    #[test]
    fn grey_text_on_white_below_threshold_is_flagged() {
        let probe = Probe {
            color: "rgb(170, 170, 170)".to_owned(),
            ..probe("p.note")
        };
        let report = analyze(&measure(vec![probe]));
        assert_eq!(rules_of(&report), ["low-contrast"]);
        assert_eq!(report.findings[0].selector, "p.note");
        assert_eq!(report.counts["low-contrast"], 1);
    }

    #[test]
    fn large_text_uses_the_lower_threshold() {
        let grey = "rgb(128, 128, 128)";
        let normal = Probe {
            color: grey.to_owned(),
            ..probe("p")
        };
        let large = Probe {
            color: grey.to_owned(),
            font_size: 24.0,
            ..probe("h2")
        };
        assert_eq!(rules_of(&analyze(&measure(vec![normal]))), ["low-contrast"]);
        assert!(analyze(&measure(vec![large])).findings.is_empty());
    }

    #[test]
    fn background_layers_are_composited_nearest_last() {
        // Black text on a dark grey card over white: the card wins, so contrast is low.
        let probe = Probe {
            color: "rgb(0, 0, 0)".to_owned(),
            backgrounds: vec![
                "rgb(40, 40, 40)".to_owned(),
                "rgb(255, 255, 255)".to_owned(),
            ],
            ..probe("div.card")
        };
        let ratio = text_contrast(&probe).unwrap_or(21.0);
        assert!(ratio < CONTRAST_NORMAL, "{ratio}");
    }

    #[test]
    fn background_images_and_unreadable_colours_are_not_judged() {
        let image = Probe {
            color: "rgb(170, 170, 170)".to_owned(),
            background_image: true,
            ..probe("p")
        };
        let odd = Probe {
            color: "oklch(0.5 0.1 200)".to_owned(),
            ..probe("p")
        };
        assert!(analyze(&measure(vec![image, odd])).findings.is_empty());
    }

    #[test]
    fn tiny_text_and_small_targets_are_flagged() {
        let tiny = Probe {
            font_size: 10.0,
            ..probe("span.legal")
        };
        let target = Probe {
            interactive: true,
            width: 30.0,
            height: 30.0,
            text_chars: 1,
            ..probe("button.close")
        };
        let rules = rules_of(&analyze(&measure(vec![tiny, target])));
        assert_eq!(rules, ["tiny-text", "small-tap-target"]);
    }

    #[test]
    fn inline_links_are_exempt_from_the_target_size() {
        let link = Probe {
            interactive: true,
            inline: true,
            width: 40.0,
            height: 18.0,
            ..probe("a.inline")
        };
        assert!(analyze(&measure(vec![link])).findings.is_empty());
    }

    #[test]
    fn skipped_heading_and_hidden_text_are_reported() {
        let h1 = Probe {
            level: 1,
            ..probe("h1")
        };
        let h3 = Probe {
            level: 3,
            ..probe("h3.jump")
        };
        let hidden = Probe {
            hidden: true,
            ..probe("p.offscreen")
        };
        let rules = rules_of(&analyze(&measure(vec![h1, h3, hidden])));
        assert_eq!(rules, ["hidden-text", "skipped-heading"]);
    }

    #[test]
    fn broken_image_is_reported_by_element() {
        let image = Probe {
            broken_image: true,
            text_chars: 0,
            ..probe("img.hero")
        };
        let report = analyze(&measure(vec![image]));
        assert_eq!(rules_of(&report), ["broken-image"]);
    }

    #[test]
    fn empty_page_is_blank_only_when_scan_is_complete() {
        let blank = Measurements {
            scanned: 3,
            visible_text_chars: 2,
            media: 0,
            ..Measurements::default()
        };
        assert_eq!(rules_of(&analyze(&blank)), ["blank-page"]);
        let cut = Measurements {
            truncated: true,
            ..blank
        };
        assert!(analyze(&cut).findings.is_empty());
    }

    #[test]
    fn media_keeps_a_page_from_counting_as_blank() {
        let canvas_game = Measurements {
            scanned: 3,
            visible_text_chars: 0,
            media: 1,
            ..Measurements::default()
        };
        assert!(analyze(&canvas_game).findings.is_empty());
    }

    #[test]
    fn findings_are_capped_and_counts_keep_the_whole_total() {
        let probes = (0..MAX_PROBES)
            .map(|i| Probe {
                font_size: 8.0,
                ..probe(&format!("span.n{i}"))
            })
            .collect();
        let report = analyze(&measure(probes));
        assert_eq!(report.total as usize, MAX_PROBES);
        assert_eq!(report.findings.len(), MAX_FINDINGS);
        assert_eq!(report.counts["tiny-text"] as usize, MAX_PROBES);
    }

    #[test]
    fn overlong_or_missing_selectors_are_skipped_and_marked_truncated() {
        let long = Probe {
            font_size: 8.0,
            ..probe(&"a".repeat(MAX_SELECTOR_CHARS + 1))
        };
        let report = analyze(&measure(vec![long]));
        assert!(report.truncated);
        assert!(report.findings.is_empty());
    }

    #[test]
    fn malformed_answer_is_an_error_not_an_empty_report() {
        assert!(report_from("not json").is_err());
        assert!(report_from("{\"probes\": 3}").is_err());
        assert!(report_from("{}").is_ok());
    }

    #[test]
    fn highlight_script_encodes_the_selector_as_a_string() {
        let script = highlight_script("a\");alert(1);(\"").unwrap_or_default();
        assert!(script.ends_with("(\"a\\\");alert(1);(\\\"\")"));
        assert!(highlight_script(&"a".repeat(MAX_SELECTOR_CHARS + 1)).is_err());
    }

    #[test]
    fn highlight_answers_are_read_and_anything_else_is_missing() {
        assert_eq!(parse_highlight("\"shown\""), "shown");
        assert_eq!(parse_highlight("\"cleared\""), "cleared");
        assert_eq!(parse_highlight("\"nope\""), "missing");
        assert_eq!(parse_highlight("null"), "missing");
    }
}
