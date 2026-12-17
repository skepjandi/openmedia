use super::*;

fn style_with(vars: &str, body: &str) -> String {
    format!(
        "/* ==UserStyle==\n@name Test Style\n@namespace x\n@version 1.2\n@description Makes things red\n{vars}==/UserStyle== */\n{body}"
    )
}

fn style(body: &str) -> String {
    style_with("", body)
}

fn convert_text(source: &str) -> Conversion {
    convert(source, |_| false)
}

fn recipe_of(conversion: &Conversion) -> Value {
    conversion
        .recipe
        .clone()
        .unwrap_or_else(|| panic!("no recipe: {:?}", conversion.report))
}

fn has(conversion: &Conversion, status: Status, needle: &str) -> bool {
    conversion
        .report
        .iter()
        .any(|entry| entry.status == status && entry.text.contains(needle))
}

const EXAMPLE: &str = "@-moz-document domain(\"example.com\") {\n h1 { opacity: 0.5; }\n}";

#[test]
fn converts_a_domain_block_into_a_validated_recipe() {
    let conversion = convert_text(&style(EXAMPLE));
    let recipe = recipe_of(&conversion);

    assert_eq!(recipe["id"], json!("custom.test-style"));
    assert_eq!(recipe["name"], json!("Test Style"));
    assert_eq!(recipe["version"], json!("1.2.0"));
    assert_eq!(recipe["origin"], json!("user"));
    assert_eq!(recipe["match"], json!(["*://*.example.com/*"]));
    assert_eq!(recipe["meta"]["summary"], json!("Makes things red"));
    assert_eq!(recipe["rules"][0]["type"], json!("css"));
    assert_eq!(recipe["rules"][0]["target"]["css"], json!("h1"));
    assert_eq!(recipe["rules"][0]["declarations"]["opacity"], json!("0.5"));
    assert!(Recipe::parse(&recipe.to_string()).is_ok());
    assert!(has(
        &conversion,
        Status::Converted,
        "1 rule(s), 0 option(s)"
    ));
}

#[test]
fn strips_important_and_keeps_later_duplicates() {
    let body = "@-moz-document domain(\"example.com\") {\n h1 { opacity: 0.5 !important; opacity: 0.8; }\n}";
    let recipe = recipe_of(&convert_text(&style(body)));
    assert_eq!(recipe["rules"][0]["declarations"]["opacity"], json!("0.8"));
}

#[test]
fn checkbox_becomes_a_switch_option_on_by_default() {
    let vars = "@var checkbox hide \"Hide ads\" 1\n";
    let body = "@-moz-document domain(\"example.com\") {\n .ad-[[hide]] { display: none; }\n}";
    let recipe = recipe_of(&convert_text(&style_with(vars, body)));

    assert_eq!(recipe["options"][0]["id"], json!("usercss-hide"));
    assert_eq!(recipe["options"][0]["label"], json!("Hide ads"));
    assert_eq!(recipe["options"][0]["default"], json!(true));
    assert_eq!(recipe["rules"][0]["option"], json!("usercss-hide"));
    assert!(recipe["rules"][0].get("choice").is_none());
    assert_eq!(recipe["rules"][0]["target"]["css"], json!(".ad-1"));
}

#[test]
fn select_becomes_a_choice_option_with_one_rule_per_value() {
    let vars = "@var select mode \"Mode\" \"block\" [none:Hidden, block:Shown, flex:Flex]\n";
    let body = "@-moz-document domain(\"example.com\") {\n .panel { display: [[mode]]; }\n}";
    let recipe = recipe_of(&convert_text(&style_with(vars, body)));

    let choices = recipe["options"][0]["choices"].as_array().expect("choices");
    let ids: Vec<&str> = choices.iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["unchanged", "v1", "v2", "v3"]);
    assert_eq!(choices[2]["label"], json!("Shown"));
    assert_eq!(recipe["options"][0]["default"], json!("v2"));
    let rules = recipe["rules"].as_array().expect("rules");
    assert_eq!(rules.len(), 3);
    assert_eq!(rules[1]["choice"], json!(["v2"]));
    assert_eq!(rules[1]["declarations"]["display"], json!("block"));
    assert_eq!(rules[1]["option"], json!("usercss-mode"));
}

#[test]
fn select_with_more_than_three_values_is_not_converted() {
    let vars = "@var select theme \"Theme\" \"a\" [a:A, b:B, c:C, d:D]\n";
    let body = "@-moz-document domain(\"example.com\") {\n .panel { display: [[theme]]; }\n}";
    let conversion = convert_text(&style_with(vars, body));

    assert!(conversion.recipe.is_none());
    assert!(has(&conversion, Status::Skipped, "more than 3 values"));
}

#[test]
fn block_using_two_switches_is_not_converted() {
    let vars = "@var checkbox a \"A\" 1\n@var checkbox b \"B\" 1\n";
    let body = "@-moz-document domain(\"example.com\") {\n .x-[[a]]-[[b]] { display: none; }\n h1 { opacity: 0.5; }\n}";
    let conversion = convert_text(&style_with(vars, body));

    assert!(has(
        &conversion,
        Status::Skipped,
        "more than one checkbox or select"
    ));
    assert_eq!(recipe_of(&conversion)["rules"].as_array().unwrap().len(), 1);
}

#[test]
fn text_variables_are_fixed_to_their_default() {
    let vars = "@var text word \"Word\" 0.5\n";
    let body = "@-moz-document domain(\"example.com\") {\n h1 { opacity: [[word]]; }\n}";
    let conversion = convert_text(&style_with(vars, body));
    let recipe = recipe_of(&conversion);

    assert_eq!(recipe["rules"][0]["declarations"]["opacity"], json!("0.5"));
    assert!(recipe["options"].as_array().unwrap().is_empty());
    assert!(has(&conversion, Status::Note, "cannot be changed"));
}

#[test]
fn undeclared_variable_skips_the_block() {
    let body = "@-moz-document domain(\"example.com\") {\n h1-[[nope]] { opacity: 0.5; }\n}";
    let conversion = convert_text(&style(body));

    assert!(conversion.recipe.is_none());
    assert!(has(&conversion, Status::Skipped, "does not declare"));
}

#[test]
fn declarations_outside_the_model_are_dropped_and_reported() {
    let body = "@-moz-document domain(\"example.com\") {\n h1 { background: url(x.png); foo-bar: 1; opacity: 0.5; }\n}";
    let conversion = convert_text(&style(body));
    let recipe = recipe_of(&conversion);
    let declarations = recipe["rules"][0]["declarations"].as_object().unwrap();

    assert_eq!(declarations.len(), 1);
    assert_eq!(declarations["opacity"], json!("0.5"));
    assert!(has(&conversion, Status::Skipped, "loads a file"));
    assert!(has(&conversion, Status::Skipped, "foo-bar"));
}

#[test]
fn a_block_with_no_supported_declarations_is_skipped() {
    let body = "@-moz-document domain(\"example.com\") {\n h1 { foo-bar: 1; }\n}";
    let conversion = convert_text(&style(body));

    assert!(conversion.recipe.is_none());
    assert!(has(
        &conversion,
        Status::Skipped,
        "no supported declarations"
    ));
}

#[test]
fn top_level_rules_that_apply_to_every_site_are_not_converted() {
    let conversion = convert_text(&style("h1 { opacity: 0.5; }"));

    assert!(conversion.recipe.is_none());
    assert!(has(&conversion, Status::Skipped, "applies to every site"));
}

#[test]
fn at_rules_are_reported_and_not_converted() {
    let body = format!(
        "@import url(\"x.css\");\n@font-face {{ font-family: x; }}\n@media (max-width: 1px) {{ h1 {{ opacity: 0.5; }} }}\n{EXAMPLE}"
    );
    let conversion = convert_text(&style(&body));

    assert!(has(&conversion, Status::Skipped, "nothing is fetched"));
    assert!(has(&conversion, Status::Skipped, "@font-face"));
    assert!(has(&conversion, Status::Skipped, "@media conditions"));
    assert!(conversion.recipe.is_some());
}

#[test]
fn unsupported_document_conditions_skip_their_rules() {
    let regexp = "@-moz-document regexp(\"x\") {\n h1 { opacity: 0.5; }\n}";
    let prefix = "@-moz-document url-prefix(\"https://example.com/\") {\n h1 { opacity: 0.5; }\n}";
    for body in [regexp, prefix] {
        let conversion = convert_text(&style(body));
        assert!(conversion.recipe.is_none());
        assert!(has(
            &conversion,
            Status::Skipped,
            "conditions are not converted"
        ));
    }
}

#[test]
fn a_host_that_is_not_a_plain_name_is_refused() {
    let body = "@-moz-document domain(\"localhost\") {\n h1 { opacity: 0.5; }\n}";
    let conversion = convert_text(&style(body));

    assert!(conversion.recipe.is_none());
    assert!(has(&conversion, Status::Skipped, "not a plain host name"));
}

#[test]
fn less_and_stylus_sources_are_refused() {
    let source = style("").replace("@namespace x", "@preprocessor stylus");
    let conversion = convert_text(&source);

    assert!(conversion.recipe.is_none());
    assert!(has(&conversion, Status::Skipped, "stylus preprocessor"));
}

#[test]
fn a_file_without_a_userstyle_header_is_refused() {
    let conversion = convert_text(EXAMPLE);

    assert!(conversion.recipe.is_none());
    assert!(has(&conversion, Status::Skipped, "no ==UserStyle== header"));
}

#[test]
fn a_style_without_a_name_is_refused() {
    let source = format!("/* ==UserStyle==\n@version 1.0\n==/UserStyle== */\n{EXAMPLE}");
    let conversion = convert_text(&source);

    assert!(conversion.recipe.is_none());
    assert!(has(&conversion, Status::Skipped, "no @name"));
}

#[test]
fn a_style_with_no_convertible_rule_produces_no_recipe() {
    let body = "@-moz-document domain(\"example.com\") {\n h1 { foo-bar: 1; }\n}";
    let conversion = convert_text(&style(body));

    assert!(conversion.recipe.is_none());
    assert!(has(
        &conversion,
        Status::Skipped,
        "no rule could be converted"
    ));
}

#[test]
fn an_invalid_version_falls_back_to_one_with_a_note() {
    let source =
        format!("/* ==UserStyle==\n@name Test\n@version abc\n==/UserStyle== */\n{EXAMPLE}");
    let conversion = convert_text(&source);

    assert_eq!(recipe_of(&conversion)["version"], json!("1.0.0"));
    assert!(has(&conversion, Status::Note, "is not x.y.z"));
}

#[test]
fn a_taken_id_gets_a_numeric_suffix() {
    let conversion = convert(&style(EXAMPLE), |id| id == "custom.test-style");

    assert_eq!(recipe_of(&conversion)["id"], json!("custom.test-style-2"));
}

#[test]
fn the_report_says_the_recipe_is_tagged_for_this_platform_only() {
    let conversion = convert_text(&style(EXAMPLE));

    assert!(has(&conversion, Status::Note, "selectors were not checked"));
    assert_eq!(
        recipe_of(&conversion)["tags"],
        json!([current_platform_tag()])
    );
}
