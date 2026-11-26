//! End-to-end tests of a site in 2 languages.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("dkt-lang-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        TempDir(dir)
    }

    fn file(&self, name: &str, content: &str) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("create dirs");
        std::fs::write(&path, content).expect("write file");
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.0.join(name)).unwrap_or_else(|_| panic!("no file {name}"))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dkt(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dkt"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run dkt")
}

fn build(dir: &TempDir) -> Output {
    let out = dir.path("out");
    dkt(&dir.0, &["site", "-o", out.to_str().expect("a path")])
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// A site with a home, a section of 2 pages and a figure, whose second page has no French twin.
fn site(dir: &TempDir, languages: &str) {
    dir.file(
        "dkt.toml",
        &format!(
            "include = [\"more\"]\n\n[site]\ndir = \"docs\"\nbase_url = \"https://example.com/d\"\n{languages}\n[[asset]]\nsrc = \"docs/.img\"\nurl = \"/img\"\n\n[[asset]]\nsrc = \"docs/01-guide/narration\"\nurl = \"/narration\"\n"
        ),
    );
    dir.file("more.toml", "[data]\nmotto = \"Hello\"\n");
    dir.file("more.fr.toml", "[data]\nmotto = \"Bonjour\"\n");
    dir.file("data/words.toml", "cards = \"The cards\"\n");
    dir.file("data/words.fr.toml", "cards = \"Les cartes\"\n");
    dir.file("docs/index.md", "# Home\n\nThe home.\n");
    dir.file("docs/index.fr.md", "# Accueil\n\nL'accueil.\n");
    dir.file("docs/01-guide/index.md", "# Guide\n\nThe guide.\n");
    dir.file("docs/01-guide/index.fr.md", "# Le guide\n\nLe guide.\n");
    dir.file(
        "docs/01-guide/01-install.md",
        "# Install\n\nRead [the use](02-use.md#start).\n\n![A figure](../.img/fig.svg)\n",
    );
    dir.file(
        "docs/01-guide/01-install.fr.md",
        "# Installer\n\nLire [l'usage](02-use.md#start).\n\n![Une figure](../.img/fig.svg)\n",
    );
    dir.file("docs/01-guide/02-use.md", "# Use\n\n## Start\n\nUse it.\n");
    dir.file(
        "docs/01-guide/03-deck.md",
        "<!-- site: page slides -->\n# Deck\n\n<!-- site: say audio=narration/a.mp3 caption=\"Hello\" -->\n\n- point\n",
    );
    dir.file(
        "docs/01-guide/03-deck.fr.md",
        "<!-- site: page slides -->\n# Présentation\n\n<!-- site: say audio=narration/a.mp3 caption=\"Bonjour\" -->\n\n- point\n",
    );
    dir.file("docs/01-guide/narration/a.mp3", "mp3");
    dir.file("docs/01-guide/narration/a.fr.mp3", "mp3");
    dir.file(
        "docs/.img/fig.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    );
    dir.file(
        "docs/.img/fig.fr.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    );
    dir.file(
        "templates/index.html",
        "{% extends \"page.html\" %}{% block main %}<p class=\"motto\">{{ data.motto }}</p>{% endblock %}",
    );
    dir.file(
        "templates/index.fr.html",
        "{% extends \"page.html\" %}{% block main %}<p class=\"motto fr\">{{ data.motto }}</p>{% endblock %}",
    );
    dir.file(
        "templates/page.html",
        "<html lang=\"{{ page.lang or site.lang }}\"><head><title>{{ page.title }}</title></head><body>{% include \"partials/languages.html\" %}<i>{{ t(\"Next\") }}</i><b class=\"cards\">{{ data.cards }}</b>{% block main %}{{ page.content }}{% endblock %}</body></html>",
    );
    dir.file(
        "templates/section.html",
        "<html lang=\"{{ site.lang }}\"><head></head><body>{% include \"partials/languages.html\" %}<h1>{{ section.title }}</h1></body></html>",
    );
}

const LANGUAGES: &str = "languages = [\"en\", \"fr\"]\n";

#[test]
fn the_default_language_keeps_its_addresses_and_another_one_lives_below_its_code() {
    let dir = TempDir::new("addresses");
    site(&dir, LANGUAGES);
    let out = build(&dir);
    assert!(out.status.success(), "{}", stderr(&out));
    for page in ["", "01-guide/", "01-guide/01-install/", "01-guide/02-use/"] {
        assert!(
            dir.path(&format!("out/{page}index.html")).is_file(),
            "{page}"
        );
        assert!(
            dir.path(&format!("out/fr/{page}index.html")).is_file(),
            "fr/{page}"
        );
    }
    let en = dir.read("out/01-guide/01-install/index.html");
    let fr = dir.read("out/fr/01-guide/01-install/index.html");
    assert!(en.contains("<html lang=\"en\">"), "{en}");
    assert!(fr.contains("<html lang=\"fr\">"), "{fr}");
    assert!(fr.contains("<h1 id=\"installer\">Installer</h1>"), "{fr}");
    assert!(
        fr.contains("href=\"/d/fr/01-guide/02-use/#start\""),
        "a link leads to the page of the same language: {fr}"
    );
    assert!(
        fr.contains("src=\"/d/img/fig.fr.svg\""),
        "the twin of a figure wins: {fr}"
    );
    assert!(en.contains("src=\"/d/img/fig.svg\""), "{en}");
    assert!(dir.path("out/img/fig.fr.svg").is_file());
    assert!(
        !dir.path("out/fr/img").exists(),
        "the assets are shared, not copied below the language"
    );
    assert!(
        dir.read("out/fr/01-guide/03-deck/index.html")
            .contains("data-file=\"/d/narration/a.fr.mp3?v=27656ffd5a\""),
        "the twin of a narration clip wins"
    );
    assert!(
        dir.read("out/01-guide/03-deck/index.html")
            .contains("data-file=\"/d/narration/a.mp3?v=27656ffd5a\"")
    );
    assert!(dir.read("out/fr/01-guide/index.html").contains("Le guide"));
    assert!(
        dir.read("out/01-guide/index.html")
            .contains("<h1>Guide</h1>")
    );
}

#[test]
fn the_switch_leads_to_the_same_page_in_the_other_language() {
    let dir = TempDir::new("switch");
    site(&dir, LANGUAGES);
    assert!(build(&dir).status.success());
    let en = dir.read("out/01-guide/01-install/index.html");
    assert!(
        en.contains("<a href=\"/d/fr/01-guide/01-install/\" hreflang=\"fr\" lang=\"fr\" data-language=\"fr\">Français</a>"),
        "{en}"
    );
    assert!(en.contains("<b lang=\"en\" aria-current=\"page\">English</b>"));
    assert!(
        en.contains("<link rel=\"alternate\" hreflang=\"fr\" href=\"/d/fr/01-guide/01-install/\">")
    );
    let fr = dir.read("out/fr/01-guide/01-install/index.html");
    assert!(
        fr.contains("<a href=\"/d/01-guide/01-install/\" hreflang=\"en\""),
        "{fr}"
    );
    let home = dir.read("out/fr/index.html");
    assert!(home.contains("<a href=\"/d/\" hreflang=\"en\""), "{home}");
    let section = dir.read("out/fr/01-guide/index.html");
    assert!(
        section.contains("<a href=\"/d/01-guide/\" hreflang=\"en\""),
        "{section}"
    );
}

#[test]
fn a_page_without_twin_shows_the_default_language_with_a_note() {
    let dir = TempDir::new("fallback");
    site(&dir, LANGUAGES);
    let out = build(&dir);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(
        stderr(&out).contains("i18n-missing: fr: docs/01-guide/02-use.md has no translation"),
        "{}",
        stderr(&out)
    );
    let fr = dir.read("out/fr/01-guide/02-use/index.html");
    assert!(fr.contains("<html lang=\"en\">"), "{fr}");
    assert!(
        fr.contains("<p class=\"dkt-untranslated\" role=\"note\" lang=\"fr\">Cette page n&#x27;est pas encore traduite.</p>")
            || fr.contains("<p class=\"dkt-untranslated\" role=\"note\" lang=\"fr\">Cette page n'est pas encore traduite.</p>"),
        "{fr}"
    );
    assert!(fr.contains("<h1 id=\"use\">Use</h1>"), "{fr}");
    let en = dir.read("out/01-guide/02-use/index.html");
    assert!(
        en.contains("data-language=\"fr\" class=\"dkt-missing\">Français</a>"),
        "the switch marks a page not translated: {en}"
    );
    assert!(!en.contains("dkt-untranslated"));
}

#[test]
fn a_missing_twin_stops_the_build_when_the_site_asks() {
    let dir = TempDir::new("strict");
    site(&dir, LANGUAGES);
    let text = dir.read("dkt.toml");
    dir.file(
        "dkt.toml",
        &format!("{text}\n[lint]\nenable = [\"i18n-missing\"]\n"),
    );
    let out = build(&dir);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("fr: docs/01-guide/02-use.md"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn the_words_the_data_and_the_templates_come_in_the_language() {
    let dir = TempDir::new("words");
    site(&dir, LANGUAGES);
    assert!(build(&dir).status.success());
    let fr = dir.read("out/fr/01-guide/01-install/index.html");
    assert!(fr.contains("<i>Suivant</i>"), "{fr}");
    assert!(fr.contains("<b class=\"cards\">Les cartes</b>"), "{fr}");
    assert!(
        fr.contains("<script type=\"application/json\" id=\"dkt-strings\">"),
        "{fr}"
    );
    assert!(fr.contains("\"Next\":\"Suivant\""));
    let home = dir.read("out/fr/index.html");
    assert!(home.contains("<p class=\"motto fr\">Bonjour</p>"), "{home}");
    let en = dir.read("out/01-guide/01-install/index.html");
    assert!(
        en.contains("<i>Next</i>") && en.contains("The cards"),
        "{en}"
    );
    assert!(!en.contains("dkt-strings"));
    assert!(
        dir.read("out/index.html")
            .contains("<p class=\"motto\">Hello</p>")
    );
}

#[test]
fn each_language_has_its_own_search_index() {
    let dir = TempDir::new("search");
    site(&dir, LANGUAGES);
    assert!(build(&dir).status.success());
    let en = dir.read("out/search.json");
    let fr = dir.read("out/fr/search.json");
    assert!(
        en.contains("\"u\":\"/d/01-guide/01-install/\"") && en.contains("Install"),
        "{en}"
    );
    assert!(
        fr.contains("\"u\":\"/d/fr/01-guide/01-install/\"") && fr.contains("Installer"),
        "{fr}"
    );
    assert!(!fr.contains("\"u\":\"/d/01-guide/"), "{fr}");
    assert!(dir.path("out/fr/widgets.js").is_file());
}

#[test]
fn a_site_with_one_language_sees_nothing_of_it() {
    let dir = TempDir::new("single");
    site(&dir, "");
    // Without languages, 2 data files that give the same key are a mistake, as they were.
    std::fs::remove_file(dir.path("data/words.fr.toml")).expect("remove the twin");
    let out = build(&dir);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(!dir.path("out/fr").exists());
    assert!(!stderr(&out).contains("i18n"));
    let page = dir.read("out/01-guide/01-install/index.html");
    assert!(page.contains("<html lang=\"en\">"));
    assert!(
        !page.contains("dkt-languages")
            && !page.contains("hreflang")
            && !page.contains("dkt-strings")
    );
    assert!(
        dir.path("out/01-guide/01-install.fr/index.html").is_file(),
        "a twin is a page of its own when the site declares no language"
    );
}

#[test]
fn lint_lists_the_documents_without_twin() {
    let dir = TempDir::new("lint");
    site(&dir, LANGUAGES);
    let out = dkt(&dir.0, &["lint", "docs"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(!out.status.success());
    assert!(
        text.contains("docs/01-guide/02-use.md:1:1: i18n-missing: no translation in fr: 02-use.fr.md does not exist"),
        "{text}"
    );
    assert_eq!(text.matches("i18n-missing").count(), 1, "{text}");
    let out = dkt(&dir.0, &["lint", "--disable", "i18n-missing", "docs"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}
