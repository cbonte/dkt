//! The themes that come with the binary.
//!
//! A theme is a set of templates and static files. A site names one with `theme` in its
//! properties file, and a directory of that name wins over a built-in one.

/// A theme held in the binary: its templates and its static files, each with its path inside.
pub struct Builtin {
    pub name: &'static str,
    pub templates: &'static [(&'static str, &'static str)],
    pub statics: &'static [(&'static str, &'static str)],
}

macro_rules! file {
    ($dir:literal, $path:literal) => {
        ($path, include_str!(concat!("../themes/", $dir, "/", $path)))
    };
}

static DOCS: Builtin = Builtin {
    name: "docs",
    templates: &[
        file!("docs", "templates/base.html"),
        file!("docs", "templates/index.html"),
        file!("docs", "templates/page.html"),
        file!("docs", "templates/section.html"),
        file!("docs", "templates/partials/brand.html"),
        file!("docs", "templates/partials/pager.html"),
        file!("docs", "templates/partials/side-top.html"),
        file!("common", "templates/partials/versions.html"),
        file!("common", "templates/partials/version-note.html"),
    ],
    statics: &[
        file!("docs", "static/docs.css"),
        file!("docs", "static/docs.js"),
        file!("docs", "static/search.js"),
        file!("common", "static/content.css"),
        file!("common", "static/widgets.css"),
        file!("common", "static/widgets.js"),
        file!("common", "static/widgets-extra.js"),
    ],
};

static PAPER: Builtin = Builtin {
    name: "paper",
    templates: &[
        file!("paper", "templates/base.html"),
        file!("paper", "templates/index.html"),
        file!("paper", "templates/page.html"),
        file!("paper", "templates/section.html"),
        file!("paper", "templates/partials/brand.html"),
        file!("paper", "templates/partials/pager.html"),
        file!("common", "templates/partials/versions.html"),
        file!("common", "templates/partials/version-note.html"),
    ],
    statics: &[
        file!("paper", "static/paper.css"),
        file!("paper", "static/paper.js"),
        file!("paper", "static/search.js"),
        file!("common", "static/content.css"),
        file!("common", "static/widgets.css"),
        file!("common", "static/widgets.js"),
        file!("common", "static/widgets-extra.js"),
    ],
};

static PLAIN: Builtin = Builtin {
    name: "plain",
    templates: &[
        file!("plain", "templates/base.html"),
        file!("plain", "templates/index.html"),
        file!("plain", "templates/page.html"),
        file!("plain", "templates/section.html"),
        file!("plain", "templates/partials/brand.html"),
        file!("plain", "templates/partials/pager.html"),
        file!("common", "templates/partials/versions.html"),
        file!("common", "templates/partials/version-note.html"),
    ],
    statics: &[
        file!("plain", "static/plain.css"),
        file!("plain", "static/search.js"),
        file!("common", "static/content.css"),
        file!("common", "static/widgets.css"),
        file!("common", "static/widgets.js"),
        file!("common", "static/widgets-extra.js"),
    ],
};

/// The files of the widgets and of the content style, written to every site build whatever its theme.
/// The theme `embed` writes them in its own form, as `write_embed_statics` of the site says.
/// A file of the theme or of the site with the same name replaces them.
pub const WIDGET_FILES: [(&str, &str); 12] = [
    (
        "theme-vars.css",
        include_str!("../themes/common/static/theme-vars.css"),
    ),
    (
        "content.css",
        include_str!("../themes/common/static/content.css"),
    ),
    (
        "widgets.css",
        include_str!("../themes/common/static/widgets.css"),
    ),
    (
        "widgets.js",
        include_str!("../themes/common/static/widgets.js"),
    ),
    (
        "widgets-extra.js",
        include_str!("../themes/common/static/widgets-extra.js"),
    ),
    (
        "scenes.css",
        include_str!("../themes/common/static/scenes.css"),
    ),
    (
        "sound.css",
        include_str!("../themes/common/static/sound.css"),
    ),
    ("sound.js", include_str!("../themes/common/static/sound.js")),
    (
        "slides-core.js",
        include_str!("../themes/common/static/slides-core.js"),
    ),
    (
        "scenes-run.js",
        include_str!("../themes/common/static/scenes-run.js"),
    ),
    (
        "scenes-kit.js",
        include_str!("../themes/common/static/scenes-kit.js"),
    ),
    (
        "scenes.js",
        include_str!("../themes/common/static/scenes.js"),
    ),
];

/// The style and the script of the selector of versions, written only into a version of a
/// documentation.
pub const VERSION_FILES: [(&str, &str); 2] = [
    (
        "versions.css",
        include_str!("../themes/common/static/versions.css"),
    ),
    (
        "versions.js",
        include_str!("../themes/common/static/versions.js"),
    ),
];

/// The page with the style and the script of the widgets, for a theme whose templates do not
/// load them.
///
/// A file that the page already loads is left alone, so a built-in theme and a theme that loads
/// them itself get nothing twice.
/// The style goes at the end of the head and the script at the end of the body.
/// A page with no element of class `dkt` gets it on its body, since the style applies inside one.
pub fn with_widgets(html: &str, base: &str) -> String {
    let marked = with_dkt_class(html);
    let html = marked.as_str();
    let loads =
        |file: &str| html.contains(&format!("/{file}\"")) || html.contains(&format!("/{file}'"));
    let mut head = String::new();
    for css in ["theme-vars.css", "content.css", "widgets.css"] {
        if !loads(css) {
            head.push_str(&format!(
                "<link rel=\"stylesheet\" href=\"{base}/{css}\">\n"
            ));
        }
    }
    let script = (!loads("widgets.js"))
        .then(|| format!("<script src=\"{base}/widgets.js\" defer></script>\n"));
    let mut out = html.to_string();
    if !head.is_empty() {
        let at = out.find("</head>").unwrap_or(0);
        out.insert_str(at, &head);
    }
    if let Some(script) = script {
        match out.rfind("</body>") {
            Some(at) => out.insert_str(at, &script),
            None => out.push_str(&script),
        }
    }
    out
}

/// Whether an element of `html` holds the class `dkt` among its classes.
fn has_dkt_class(html: &str) -> bool {
    html.split("class=\"").skip(1).any(|rest| {
        rest.split('"')
            .next()
            .is_some_and(|value| value.split_ascii_whitespace().any(|c| c == "dkt"))
    })
}

/// The page with the class `dkt` on its body, unless an element already holds it.
fn with_dkt_class(html: &str) -> String {
    if has_dkt_class(html) {
        return html.to_string();
    }
    let Some(at) = html.find("<body") else {
        return html.to_string();
    };
    let tag_end = html[at..].find('>').map_or(html.len(), |e| at + e);
    let tag = &html[at..tag_end];
    let mut out = html.to_string();
    match tag.find("class=\"") {
        Some(c) => out.insert_str(at + c + "class=\"".len(), "dkt "),
        None => out.insert_str(at + "<body".len(), " class=\"dkt\""),
    }
    out
}

/// The style sheets that `dkt.css` of the embed theme joins, in this order.
pub const EMBED_CSS: [&str; 3] = ["embed.css", "content.css", "widgets.css"];

/// The style sheets that the scripts of an embed build load when a page needs them.
pub const EMBED_LATER_CSS: [&str; 2] = ["scenes.css", "sound.css"];

/// The scripts of an embed build.
pub const EMBED_SCRIPTS: [&str; 7] = [
    "widgets.js",
    "widgets-extra.js",
    "sound.js",
    "slides-core.js",
    "scenes-run.js",
    "scenes-kit.js",
    "scenes.js",
];

/// Style sheets put inside the cascade layer `dkt`, so that a rule of the host page wins over them.
pub fn layered(sheets: &[&str]) -> String {
    let mut out = String::from("@layer dkt {\n");
    for sheet in sheets {
        out.push_str(sheet.trim_end());
        out.push('\n');
    }
    out.push_str("}\n");
    out
}

/// The text of a common file of the widgets, by its name.
pub fn widget_file(name: &str) -> Option<&'static str> {
    WIDGET_FILES
        .iter()
        .find(|(p, _)| *p == name)
        .map(|(_, t)| *t)
}

/// The templates that every theme can include, its own of the same name winning.
const COMMON_TEMPLATES: [(&str, &str); 1] = [(
    "partials/languages.html",
    include_str!("../themes/common/templates/partials/languages.html"),
)];

/// The text of the common template `name`.
pub fn common_template(name: &str) -> Option<&'static str> {
    COMMON_TEMPLATES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| *t)
}

/// The theme a site gets when it names none.
pub const DEFAULT: &str = "docs";

/// The theme that writes the pages as fragments for an application, with a manifest.
pub const EMBED: &str = "embed";

static EMBED_THEME: Builtin = Builtin {
    name: EMBED,
    templates: &[],
    statics: &[file!("embed", "static/embed.css")],
};

static ALL: &[&Builtin] = &[&DOCS, &PAPER, &PLAIN, &EMBED_THEME];

/// The built-in theme called `name`.
pub fn builtin(name: &str) -> Option<&'static Builtin> {
    ALL.iter().copied().find(|t| t.name == name)
}

/// The names of the built-in themes.
pub fn names() -> Vec<&'static str> {
    ALL.iter().map(|t| t.name).collect()
}

impl Builtin {
    /// The text of the template `name`, such as `base.html` or `partials/hero.html`.
    pub fn template(&self, name: &str) -> Option<&'static str> {
        let wanted = format!("templates/{name}");
        self.templates
            .iter()
            .find(|(p, _)| *p == wanted)
            .map(|(_, t)| *t)
    }

    /// The static files with their path under the output directory.
    pub fn static_files(&self) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
        self.statics
            .iter()
            .map(|(p, t)| (p.strip_prefix("static/").unwrap_or(p), *t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_holds_the_templates_a_site_needs() {
        for name in names().into_iter().filter(|n| *n != EMBED) {
            let theme = builtin(name).unwrap();
            for template in [
                "base.html",
                "index.html",
                "page.html",
                "section.html",
                "partials/brand.html",
                "partials/pager.html",
                "partials/versions.html",
                "partials/version-note.html",
            ] {
                assert!(
                    theme.template(template).is_some(),
                    "{name} lacks {template}"
                );
            }
            assert!(
                theme
                    .static_files()
                    .any(|(p, _)| p == format!("{name}.css"))
            );
            for shared in [
                "content.css",
                "widgets.css",
                "widgets.js",
                "widgets-extra.js",
            ] {
                assert!(
                    theme.static_files().any(|(p, _)| p == shared),
                    "{name} lacks {shared}"
                );
            }
        }
        assert!(builtin("nothing").is_none());
        assert!(builtin(DEFAULT).is_some());
    }

    /// The rules of the widgets that sit inside the media query that starts with `query`.
    fn inside_media(css: &str, query: &str) -> String {
        let start = css.find(query).expect("the media query");
        let body = &css[start..];
        let mut depth = 0;
        for (i, c) in body.char_indices() {
            match c {
                '{' => depth += 1,
                '}' if depth == 1 => return body[..i].to_string(),
                '}' => depth -= 1,
                _ => {}
            }
        }
        body.to_string()
    }

    #[test]
    fn the_slides_take_a_phone_in_portrait_and_in_landscape_and_leave_a_desktop() {
        let css = WIDGET_FILES
            .iter()
            .find(|(p, _)| *p == "widgets.css")
            .map(|(_, t)| *t)
            .unwrap();
        let phone = inside_media(
            css,
            "@media (max-width: 640px), (max-height: 480px) and (orientation: landscape)",
        );
        for rule in [
            "position: static",
            "order: 2",
            "order: 3",
            "flex-wrap: nowrap",
            "min-width: 44px",
            "min-height: 44px",
            "env(safe-area-inset-bottom)",
        ] {
            assert!(phone.contains(rule), "the phone lacks {rule}");
        }
        assert!(
            !phone.contains("flex-wrap: wrap"),
            "the bar of a phone wraps"
        );
        let desktop = css
            .lines()
            .find(|l| {
                l.starts_with(
                    ":where(.dkt) .dkt-slides.dkt-presenting.dkt-captions > .dkt-slides-caption.dkt-caption-on",
                )
            })
            .unwrap();
        assert!(
            desktop.contains("position: absolute"),
            "the caption of a desktop moved"
        );
        assert!(
            inside_media(
                css,
                "@media (max-height: 480px) and (orientation: landscape) {"
            )
            .contains("2 * 1.4em")
        );
    }

    /// The selectors of the rules of `css`, and the custom properties that it declares and reads.
    /// The rules inside `@media`, `@container`, `@supports` and `@layer` count, the frames of
    /// `@keyframes` do not.
    fn selectors(css: &str) -> Vec<String> {
        let mut out = Vec::new();
        // What each open block holds: rules, or declarations and frames that hold no selector.
        let mut rules = vec![true];
        let mut prelude = String::new();
        let mut chars = css.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '/' && chars.peek() == Some(&'*') {
                chars.next();
                let mut last = ' ';
                for d in chars.by_ref() {
                    if last == '*' && d == '/' {
                        break;
                    }
                    last = d;
                }
                continue;
            }
            let in_rules = *rules.last().expect("a block");
            match c {
                '{' => {
                    let head = prelude.trim().to_string();
                    prelude.clear();
                    if !in_rules {
                        rules.push(false);
                    } else if head.starts_with('@') {
                        let nested = ["@media", "@container", "@supports", "@layer"]
                            .iter()
                            .any(|at| head.starts_with(at));
                        rules.push(nested);
                    } else {
                        let mut depth = 0;
                        let mut one = String::new();
                        for ch in head.chars() {
                            match ch {
                                '(' | '[' => depth += 1,
                                ')' | ']' => depth -= 1,
                                _ => {}
                            }
                            if ch == ',' && depth == 0 {
                                out.push(one.trim().to_string());
                                one.clear();
                            } else {
                                one.push(ch);
                            }
                        }
                        out.push(one.trim().to_string());
                        rules.push(false);
                    }
                }
                '}' => {
                    prelude.clear();
                    rules.pop();
                }
                ';' if in_rules => prelude.clear(),
                _ => prelude.push(c),
            }
        }
        out
    }

    /// The names of the custom properties that `css` reads with `var()`.
    fn reads(css: &str) -> Vec<String> {
        css.split("var(--")
            .skip(1)
            .map(|rest| {
                rest.chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                    .collect()
            })
            .collect()
    }

    /// The style sheets of the content, which apply inside `.dkt` and nowhere else.
    fn content_sheets() -> Vec<(&'static str, &'static str)> {
        let mut sheets: Vec<(&str, &str)> = WIDGET_FILES
            .iter()
            .filter(|(p, _)| p.ends_with(".css") && *p != "theme-vars.css")
            .copied()
            .collect();
        sheets.extend(builtin(EMBED).unwrap().static_files());
        sheets
    }

    #[test]
    fn every_rule_of_the_content_applies_inside_dkt() {
        let sheets = content_sheets();
        assert_eq!(sheets.len(), 5);
        for (name, css) in sheets {
            let found = selectors(css);
            assert!(found.len() > 5, "{name}");
            for selector in found {
                let inside = selector == ".dkt"
                    || selector.starts_with(".dkt:")
                    || selector.starts_with(":where(.dkt) ")
                    || selector.starts_with("html :where(.dkt) ")
                    || selector == "html.dkt-presenting";
                assert!(inside, "{name}: {selector} applies outside .dkt");
            }
        }
    }

    #[test]
    fn a_selector_outside_dkt_is_found() {
        let css = "@media (x) { a b { c: d; } }\n@keyframes k { from { e: f; } }\n:where(.dkt) g, h { i: j; }";
        assert_eq!(selectors(css), ["a b", ":where(.dkt) g", "h"]);
    }

    #[test]
    fn the_content_reads_only_the_variables_of_dkt_and_its_own() {
        for (name, css) in content_sheets() {
            for read in reads(css) {
                let own = css.contains(&format!("--{read}:"));
                assert!(
                    read.starts_with("dkt-") || own,
                    "{name} reads --{read}, which a host page could set"
                );
            }
        }
        let vars = widget_file("theme-vars.css").unwrap();
        for theme in ["fg", "bg", "muted", "line", "surface", "accent", "mono"] {
            assert!(vars.contains(&format!("--dkt-{theme}: var(--{theme})")));
        }
    }

    #[test]
    fn a_page_that_loads_nothing_gets_the_style_and_the_script() {
        let page = with_widgets(
            "<html><head><title>T</title></head><body>x</body></html>",
            "/s",
        );
        assert_eq!(
            page,
            "<html><head><title>T</title><link rel=\"stylesheet\" href=\"/s/theme-vars.css\">\n<link rel=\"stylesheet\" href=\"/s/content.css\">\n<link rel=\"stylesheet\" href=\"/s/widgets.css\">\n</head><body class=\"dkt\">x<script src=\"/s/widgets.js\" defer></script>\n</body></html>"
        );
    }

    #[test]
    fn a_page_that_loads_the_files_gets_nothing_twice() {
        let page = "<head><link rel=\"stylesheet\" href=\"/theme-vars.css\"><link rel=\"stylesheet\" href=\"/content.css\"><link rel=\"stylesheet\" href=\"/widgets.css\"></head><body><main class=\"prose dkt\"></main><script src=\"/widgets.js\" defer></script></body>";
        assert_eq!(with_widgets(page, ""), page);
    }

    #[test]
    fn a_page_that_only_mentions_the_files_in_its_text_still_gets_them() {
        let page =
            "<body><code>widgets.js</code> and <pre>href=&quot;/widgets.css&quot;</pre></body>";
        let out = with_widgets(page, "");
        assert_eq!(out.matches("widgets.js").count(), 2);
        assert!(out.contains("<script src=\"/widgets.js\" defer></script>"));
    }

    #[test]
    fn a_page_without_head_or_body_gets_them_at_the_start_and_the_end() {
        let out = with_widgets("<p>x</p>", "");
        assert!(out.starts_with("<link rel=\"stylesheet\" href=\"/theme-vars.css\">"));
        assert!(out.ends_with("<script src=\"/widgets.js\" defer></script>\n"));
    }
}
