use serde::Serialize;

use crate::error::Result;

const RENDERER: &str = include_str!("widget.js");

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PageWidget {
    pub label: String,
    pub value: String,
    pub unit: Option<String>,
    pub placement: &'static str,
    pub selector: Option<String>,
}

pub(crate) fn page_script(widgets: &[PageWidget]) -> Result<String> {
    if widgets.is_empty() {
        return Ok(String::new());
    }
    let json = serde_json::to_string(widgets)?
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    Ok(RENDERER.replace("WIDGETS", &json))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_literals_escape_markup_quotes_and_javascript_line_separators() {
        let script = page_script(&[PageWidget {
            label: "value\"".into(),
            value: "</script>\"\u{2028}".into(),
            unit: None,
            placement: "badge",
            selector: None,
        }])
        .expect("serialize widget");
        assert!(!script.contains("</script>"));
        assert!(script.contains("\\u003c/script\\u003e"));
        assert!(script.contains("\\\""));
        assert!(script.contains("\\u2028"));
    }

    #[test]
    fn app_renderer_writes_values_as_text_and_discloses_them_to_the_page() {
        // Literals are intentionally disclosed to the page; the closed root only isolates styles.
        assert!(RENDERER.contains("textContent"));
        assert!(!RENDERER.contains("innerHTML"));
    }
}
