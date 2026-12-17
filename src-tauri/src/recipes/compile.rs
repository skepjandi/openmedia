use std::collections::BTreeMap;
use std::fmt::Write;

use serde::Serialize;

use super::crowd::{self, CROWD_RUNTIME, PageCrowd};
use super::matcher::Matcher;
use super::prune::{self, PRUNE_RUNTIME, PagePrune};
use super::route::RouteGlob;
use super::schema::{
    BlockKey, DarkFixMethod, DarkFixMode, OptionValue, Recipe, Reveal, Rule, Selected, Target,
    VideoMenuKind,
};
use super::script_policy::wrap;
use crate::error::{Error, Result};
use crate::library::{LocalBlockLists, LocalMuteWordSettings};

/// The user's saved settings: recipe id, then option id. An option with no entry keeps the
/// recipe's own default.
pub type OptionChoices = BTreeMap<String, BTreeMap<String, OptionValue>>;

#[derive(Serialize)]
struct PageRecipe {
    id: String,
    matchers: Vec<Matcher>,
    css: String,
    scripts: Vec<usize>,
    menus: Vec<PageMenu>,
    prunes: Vec<PagePrune>,
    redirects: Vec<PageRedirect>,
    crowds: Vec<PageCrowd>,
    darks: Vec<PageDark>,
    targets: Vec<PageTarget>,
    scroll_stops: Vec<PageScrollStop>,
}

/// A `dark` rule as the dark mode engine reads it from `openmedia.darkFixes`.
#[derive(Serialize)]
struct PageDark {
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<DarkFixMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    method: Option<DarkFixMethod>,
    invert: Vec<String>,
}

/// A `redirect` rule as the page's runtime reads it (`route_redirect.js`): the compiled path glob
/// and the same-site path to go to.
#[derive(Serialize)]
struct PageRedirect {
    id: String,
    #[serde(flatten)]
    glob: RouteGlob,
    to: String,
}

/// A `videoMenu` rule as the page's runtime reads it (`video_menu.js`): selectors and one way to
/// tell the entry in use, nothing that runs.
#[derive(Serialize)]
struct PageMenu {
    kind: VideoMenuKind,
    title: String,
    open: Vec<String>,
    items: String,
    selected: Selected,
    close: Option<String>,
}

/// A target the runtime marks: its declarations apply to the matching elements, and the words
/// or the account block list, if any, narrow which of them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PageTarget {
    target: Target,
    declarations: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reveal: Option<Reveal>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    mute_words: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    block: Option<PageBlock>,
}

/// A `blockList` rule as the runtime reads it: how to read an item's account key, and the keys
/// the reader blocks and keeps visible. The runtime reports the rule back by recipe and rule id,
/// so the account actions of the picker can name it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PageBlock {
    recipe: String,
    rule: String,
    key: BlockKey,
    blocked: Vec<String>,
    allowed: Vec<String>,
}

/// The runtime applies only a recipe-declared container, item selector and load sentinel.
#[derive(Serialize)]
struct PageScrollStop {
    id: String,
    container: String,
    items: String,
    sentinel: String,
    limit: usize,
    matchers: Vec<Matcher>,
}

/// The runtime is embedded only for recipes with an enabled scroll-stop rule.
const SCROLL_STOP_RUNTIME: &str = include_str!("../scroll_stop.js");

const MAX_PAGE_SCROLL_STOP_RULES: usize = 16;

/// The runtime of the `videoMenu` rules, embedded only in a page script that has some.
const MENU_RUNTIME: &str = include_str!("../video_menu.js");

/// The runtime of the `redirect` rules, embedded only in a page script that has some.
const REDIRECT_RUNTIME: &str = include_str!("../route_redirect.js");

/// The bounded semantic target matcher, embedded only for recipes using semantic predicates.
const TARGET_RUNTIME: &str = include_str!("../target_runtime.js");

#[cfg(test)]
pub fn recipe_css(recipe: &Recipe, choices: &OptionChoices) -> String {
    let saved = choices.get(&recipe.id);
    css_of(
        recipe
            .rules
            .iter()
            .filter(|rule| recipe.rule_applies(rule, saved)),
        &recipe.id,
        &LocalMuteWordSettings::new(),
    )
}

fn has_mute_words(settings: &LocalMuteWordSettings, recipe_id: &str, rule_id: &str) -> bool {
    settings
        .get(recipe_id)
        .and_then(|rules| rules.get(rule_id))
        .is_some_and(|settings| settings.enabled && !settings.words.is_empty())
}

fn css_of<'a>(
    rules: impl Iterator<Item = &'a Rule>,
    recipe_id: &str,
    mute_words: &LocalMuteWordSettings,
) -> String {
    let mut css = String::new();
    for rule in rules {
        let muted = has_mute_words(mute_words, recipe_id, rule.id());
        let _ = match rule {
            Rule::Hide { target, .. } if target.has_semantics() || muted => Ok(()),
            Rule::Hide { target, .. } => writeln!(css, "{}{{display:none!important}}", target.css),
            Rule::Script { .. }
            | Rule::VideoMenu { .. }
            | Rule::Prune { .. }
            | Rule::Redirect { .. }
            | Rule::BlockList { .. }
            | Rule::SponsorBlock { .. }
            | Rule::DislikeCount { .. }
            | Rule::Dark { .. }
            | Rule::ScrollStop { .. } => Ok(()),
            Rule::Css { target, .. } if target.has_semantics() || muted => Ok(()),
            Rule::Css {
                target,
                declarations,
                reveal,
                ..
            } => {
                let body: String = declarations
                    .iter()
                    .map(|(property, value)| format!("{property}:{value}!important;"))
                    .collect();
                writeln!(css, "{}", reveal_css(&target.css, *reveal, &body))
            }
        };
    }
    css
}

/// The CSS a css rule compiles to: its declarations apply while the element is not revealed.
/// A hover reveal applies only where the device can hover; elsewhere it reveals on press, so a
/// sticky touch hover never reveals and a tap is never taken from the site.
fn reveal_css(selector: &str, reveal: Option<Reveal>, body: &str) -> String {
    let block = format!("{{{body}}}");
    match reveal {
        None => format!("{selector}{{{body}}}"),
        Some(Reveal::Hover) => format!(
            "@media (hover: hover){{:is({selector}):not(:hover):not(:focus-within){block}}}\
             @media not all and (hover: hover){{:is({selector}):not(:active){block}}}"
        ),
        Some(Reveal::Press) => format!(":is({selector}):not(:active){{{body}}}"),
    }
}

fn matchers_of(patterns: &[String]) -> Result<Vec<Matcher>> {
    patterns
        .iter()
        .map(|pattern| Matcher::parse(pattern))
        .collect()
}

/// The page entries of one recipe: the rules with no `on` apply wherever the recipe matches, and
/// the rules limited to some patterns form one entry for those patterns.
fn page_recipes(
    recipe: &Recipe,
    choices: &OptionChoices,
    mute_words: &LocalMuteWordSettings,
    block_lists: &LocalBlockLists,
    scripts: &mut Vec<String>,
) -> Result<Vec<PageRecipe>> {
    let saved = choices.get(&recipe.id);
    let applying: Vec<&Rule> = recipe
        .rules
        .iter()
        .filter(|rule| recipe.rule_applies(rule, saved))
        .collect();
    let mut scopes: Vec<Option<&[String]>> = Vec::new();
    for rule in &applying {
        if !scopes.contains(&rule.on()) {
            scopes.push(rule.on());
        }
    }
    if scopes.is_empty() {
        scopes.push(None);
    }
    scopes
        .into_iter()
        .map(|scope| {
            let matchers = matchers_of(scope.unwrap_or(&recipe.matches))?;
            let scoped = || applying.iter().copied().filter(|rule| rule.on() == scope);
            let indices = scoped()
                .filter_map(|rule| match rule {
                    Rule::Script { code, .. } => Some(code),
                    _ => None,
                })
                .map(|code| {
                    scripts.push(wrap(code));
                    scripts.len() - 1
                })
                .collect();
            let menus = scoped()
                .filter_map(|rule| match rule {
                    Rule::VideoMenu {
                        kind,
                        title,
                        open,
                        items,
                        selected,
                        close,
                        ..
                    } => Some(PageMenu {
                        kind: *kind,
                        title: title.trim().to_owned(),
                        open: open.iter().map(|target| target.css.clone()).collect(),
                        items: items.css.clone(),
                        selected: selected.clone(),
                        close: close.as_ref().map(|target| target.css.clone()),
                    }),
                    _ => None,
                })
                .collect();
            let prunes = scoped()
                .filter_map(|rule| match rule {
                    Rule::Prune { urls, remove, .. } => Some(prune::page_rule(urls, remove)),
                    _ => None,
                })
                .collect();
            let redirects = scoped()
                .filter_map(|rule| match rule {
                    Rule::Redirect { id, when, to, .. } => {
                        Some(RouteGlob::parse(&when.path).map(|glob| PageRedirect {
                            id: id.clone(),
                            glob,
                            to: to.clone(),
                        }))
                    }
                    _ => None,
                })
                .collect::<Result<Vec<_>>>()?;
            let crowds = scoped()
                .filter_map(|rule| match rule {
                    Rule::SponsorBlock {
                        id,
                        video_id,
                        categories,
                        ..
                    } => Some(crowd::sponsor_block_page(id, video_id, categories)),
                    Rule::DislikeCount {
                        id,
                        video_id,
                        target,
                        ..
                    } => Some(crowd::dislike_count_page(id, video_id, target)),
                    _ => None,
                })
                .collect();
            let darks = scoped()
                .filter_map(|rule| match rule {
                    Rule::Dark {
                        mode,
                        method,
                        invert,
                        ..
                    } => Some(PageDark {
                        mode: *mode,
                        method: *method,
                        invert: invert.clone(),
                    }),
                    _ => None,
                })
                .collect();
            let mut targets: Vec<PageTarget> = scoped()
                .filter_map(|rule| {
                    let words = mute_words
                        .get(&recipe.id)
                        .and_then(|rules| rules.get(rule.id()))
                        .filter(|settings| settings.enabled)
                        .map(|settings| settings.words.clone())
                        .unwrap_or_default();
                    match rule {
                        Rule::Hide { target, .. }
                            if target.has_semantics() || !words.is_empty() =>
                        {
                            Some((
                                target.clone(),
                                BTreeMap::from([("display".into(), "none".into())]),
                                None,
                                words,
                            ))
                        }
                        Rule::Css {
                            target,
                            declarations,
                            reveal,
                            ..
                        } if target.has_semantics() || !words.is_empty() => {
                            Some((target.clone(), declarations.clone(), *reveal, words))
                        }
                        _ => None,
                    }
                })
                .map(|(target, declarations, reveal, mute_words)| PageTarget {
                    target,
                    declarations,
                    reveal,
                    mute_words,
                    block: None,
                })
                .collect();
            targets.extend(scoped().filter_map(|rule| match rule {
                Rule::BlockList { id, item, key, .. } => {
                    let list = block_lists
                        .get(&recipe.id)
                        .and_then(|rules| rules.get(id.as_str()));
                    Some(PageTarget {
                        target: item.clone(),
                        declarations: BTreeMap::from([("display".into(), "none".into())]),
                        reveal: None,
                        mute_words: Vec::new(),
                        block: Some(PageBlock {
                            recipe: recipe.id.clone(),
                            rule: id.clone(),
                            key: key.clone(),
                            blocked: list.map_or_else(Vec::new, |list| {
                                list.blocked
                                    .iter()
                                    .map(|account| account.key.clone())
                                    .collect()
                            }),
                            allowed: list.map_or_else(Vec::new, |list| {
                                list.allowed
                                    .iter()
                                    .map(|account| account.key.clone())
                                    .collect()
                            }),
                        }),
                    })
                }
                _ => None,
            }));
            let scroll_stops = scoped()
                .filter_map(|rule| match rule {
                    Rule::ScrollStop {
                        id,
                        container,
                        items,
                        sentinel,
                        limit,
                        ..
                    } => Some(PageScrollStop {
                        id: id.clone(),
                        container: container.clone(),
                        items: items.clone(),
                        sentinel: sentinel.clone(),
                        limit: *limit,
                        matchers: matchers.clone(),
                    }),
                    _ => None,
                })
                .collect();
            Ok(PageRecipe {
                id: recipe.id.clone(),
                matchers,
                css: css_of(scoped(), &recipe.id, mute_words),
                scripts: indices,
                menus,
                prunes,
                redirects,
                crowds,
                darks,
                targets,
                scroll_stops,
            })
        })
        .collect()
}

/// One script for every recipe, run at document start in each frame. The page matches its own
/// location against the recipes, so a single script stays correct across navigations. Script
/// rules are embedded as raw function expressions, each validated to be exactly one, so the page
/// needs neither `eval` nor `new Function`.
pub fn page_script(recipes: &[Recipe], choices: &OptionChoices) -> Result<String> {
    page_script_with_local_settings(
        recipes,
        choices,
        &LocalMuteWordSettings::new(),
        &LocalBlockLists::new(),
    )
}

pub fn page_script_with_local_settings(
    recipes: &[Recipe],
    choices: &OptionChoices,
    mute_words: &LocalMuteWordSettings,
    block_lists: &LocalBlockLists,
) -> Result<String> {
    let mut scripts = Vec::new();
    let page: Vec<PageRecipe> = recipes
        .iter()
        .map(|recipe| page_recipes(recipe, choices, mute_words, block_lists, &mut scripts))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    let json = serde_json::to_string(&page).map_err(|e| Error::Recipe(e.to_string()))?;
    let scroll_stop_count: usize = page.iter().map(|recipe| recipe.scroll_stops.len()).sum();
    if scroll_stop_count > MAX_PAGE_SCROLL_STOP_RULES {
        return Err(Error::Recipe(format!(
            "page has more than {MAX_PAGE_SCROLL_STOP_RULES} scroll-stop rules"
        )));
    }
    let menu_runtime = if page.iter().any(|recipe| !recipe.menus.is_empty()) {
        MENU_RUNTIME.trim()
    } else {
        "null"
    };
    let prune_runtime = if page.iter().any(|recipe| !recipe.prunes.is_empty()) {
        PRUNE_RUNTIME.trim()
    } else {
        "null"
    };
    let redirect_runtime = if page.iter().any(|recipe| !recipe.redirects.is_empty()) {
        REDIRECT_RUNTIME.trim()
    } else {
        "null"
    };
    let crowd_runtime = if page.iter().any(|recipe| !recipe.crowds.is_empty()) {
        CROWD_RUNTIME.trim()
    } else {
        "null"
    };
    let target_runtime = if page.iter().any(|recipe| !recipe.targets.is_empty()) {
        TARGET_RUNTIME.trim()
    } else {
        "null"
    };
    let scroll_stop_runtime = if page.iter().any(|recipe| !recipe.scroll_stops.is_empty()) {
        SCROLL_STOP_RUNTIME.trim()
    } else {
        "null"
    };
    let scripts = scripts.join(",\n");
    Ok(format!(
        r#"(() => {{
  try {{
    const cleanupKey = Symbol.for("openmedia.cleanup");
    const cleanups = window[cleanupKey];
    if (cleanups) {{
      window[cleanupKey] = [];
      cleanups.forEach((cleanup) => {{ try {{ cleanup(); }} catch (_) {{}} }});
    }}
    const scripts = [{scripts}];
    const recipes = {json};
    const here = window.location;
    const found = recipes.filter((recipe) => recipe.matchers.some((m) =>
      (m.scheme === "*" || m.scheme + ":" === here.protocol) &&
      new RegExp(m.host).test(here.hostname) &&
      new RegExp(m.path).test(here.pathname)));
    const css = found.map((recipe) => recipe.css).join("\n");
    const redirectRuntime = {redirect_runtime};
    const redirects = recipes.reduce((all, recipe) => all.concat(recipe.redirects.map((rule) =>
      Object.assign({{ key: recipe.id + "/" + rule.id, matchers: recipe.matchers }}, rule))), []);
    if (redirectRuntime && redirects.length) {{
      try {{ redirectRuntime(redirects); }} catch (_) {{}}
    }}
    const menuRuntime = {menu_runtime};
    const menus = found.reduce((all, recipe) => all.concat(recipe.menus), []);
    if (menuRuntime && menus.length) {{
      try {{ menuRuntime(menus); }} catch (_) {{}}
    }}
    const pruneRuntime = {prune_runtime};
    const prunes = found.reduce((all, recipe) => all.concat(recipe.prunes), []);
    const pruneState = window[Symbol.for("openmedia.prune")];
    if (pruneRuntime && prunes.length) {{
      try {{ pruneRuntime(prunes); }} catch (_) {{}}
    }} else if (pruneState) {{
      try {{ pruneState.rules = []; }} catch (_) {{}}
    }}
    const crowdRuntime = {crowd_runtime};
    const crowds = found.reduce((all, recipe) => all.concat(recipe.crowds), []);
    const crowdState = window[Symbol.for("openmedia.crowd")];
    if (crowdRuntime && crowds.length) {{
      try {{ crowdRuntime(crowds); }} catch (_) {{}}
    }} else if (crowdState) {{
      try {{ crowdState.set([]); }} catch (_) {{}}
    }}
    const targetRuntime = {target_runtime};
    const targetState = window[Symbol.for("openmedia.targetRuntime")];
    if (targetState) {{ try {{ targetState.stop(); }} catch (_) {{}} }}
    const targetRules = found.reduce((all, recipe) => all.concat(recipe.targets), []);
    if (targetRuntime && targetRules.length) {{
      try {{ targetRuntime(targetRules); }} catch (_) {{}}
    }}
    const scrollStopRuntime = {scroll_stop_runtime};
    const scrollStops = recipes.reduce((all, recipe) => all.concat(recipe.scroll_stops), []);
    const scrollStopState = window[Symbol.for("openmedia.scrollStop")];
    if (scrollStopRuntime) {{
      try {{ scrollStopRuntime(scrollStops); }} catch (_) {{}}
    }} else if (scrollStopState) {{
      try {{ scrollStopState.set([]); }} catch (_) {{}}
    }}
    const darkFixes = found.reduce((all, recipe) => all.concat(recipe.darks), []);
    const darkKey = Symbol.for("openmedia.darkFixes");
    if (darkFixes.length) document[darkKey] = darkFixes;
    else delete document[darkKey];
    const run = (index) => {{
      try {{ scripts[index].call(undefined); }} catch (_) {{}}
    }};
    const indices = found.reduce((all, recipe) => all.concat(recipe.scripts), []);
    if (indices.length) {{
      if (document.readyState === "loading") {{
        document.addEventListener("DOMContentLoaded", () => indices.forEach(run), {{ once: true }});
      }} else indices.forEach(run);
    }}
    if (css) {{
      const style = document.createElement("style");
      style.setAttribute("data-openmedia", "");
      style.textContent = css;
      const attach = () => (document.head || document.documentElement).appendChild(style);
      if (document.documentElement) attach();
      else new MutationObserver((_, observer) => {{
        if (document.documentElement) {{ observer.disconnect(); attach(); }}
      }}).observe(document, {{ childList: true }});
    }}
  }} catch (_) {{}}
}})();"#
    ))
}

#[cfg(test)]
mod reveal_tests {
    use super::{Reveal, reveal_css};

    #[test]
    fn without_a_reveal_the_declarations_apply_to_the_selector() {
        assert_eq!(
            reveal_css("img", None, "filter:blur(8px)!important;"),
            "img{filter:blur(8px)!important;}"
        );
    }

    #[test]
    fn a_press_reveal_drops_the_declarations_while_the_element_is_active() {
        assert_eq!(
            reveal_css("img", Some(Reveal::Press), "filter:blur(8px)!important;"),
            ":is(img):not(:active){filter:blur(8px)!important;}"
        );
    }

    #[test]
    fn a_hover_reveal_falls_back_to_press_where_the_device_cannot_hover() {
        assert_eq!(
            reveal_css("img", Some(Reveal::Hover), "filter:blur(8px)!important;"),
            "@media (hover: hover){:is(img):not(:hover):not(:focus-within){filter:blur(8px)!important;}}\
             @media not all and (hover: hover){:is(img):not(:active){filter:blur(8px)!important;}}"
        );
    }
}
