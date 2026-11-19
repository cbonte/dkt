//! A search index for a built site: the title of every page and of every section of every page.
//!
//! The index is one JSON file at the root of the site. A theme reads it in the browser and matches
//! what the reader types against the titles.
//!
//! An entry of a page with conditions, or of a heading inside a conditional block, carries the
//! full list of names a reader needs to see it, in `if`.
//! The words of an `alias` inside a block that its heading is not in form an entry of their own.

use std::collections::{HashMap, HashSet};

use crate::page::{Alias, Heading};

/// Name of the index file at the root of the output directory.
pub const FILE: &str = "search.json";

/// The deepest heading level that is indexed.
const DEEPEST: u8 = 4;

/// A title the reader can reach.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// The title of the page or of the section.
    pub title: String,
    /// The title of the page that holds it.
    pub page: String,
    /// Where it leads: the address of the page, with the anchor of the section.
    pub url: String,
    /// 1 for a page, 2 and more for a section.
    pub level: u8,
    /// The title of the section above, for a section under another section.
    pub parent: String,
    /// The description of a page.
    pub description: String,
    /// Words that find it besides its title.
    pub aliases: String,
    /// The names a reader needs to see it.
    pub cond: Vec<String>,
}

/// What the index needs to know of a page.
pub struct Source<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub url: &'a str,
    pub headings: &'a [Heading],
    pub aliases: &'a [Alias],
    /// The names a reader needs to see the page.
    pub cond: &'a [String],
}

/// The words given to the heading with this id, or to the page when `id` is its first level one
/// heading or when the alias was written above every heading.
/// Only the aliases written under the conditions of the entry, `cond`, count.
fn words(aliases: &[Alias], cond: &[String], matches: impl Fn(Option<&str>) -> bool) -> String {
    let found: Vec<&str> = aliases
        .iter()
        .filter(|a| matches(a.anchor.as_deref()) && a.cond.iter().all(|n| cond.contains(n)))
        .map(|a| a.words.as_str())
        .collect();
    found.join(" ")
}

/// The entries that the aliases written under more conditions than their heading make: one per
/// alias, with the title and the address of the heading.
fn gated_aliases(
    aliases: &[Alias],
    cond: &[String],
    matches: impl Fn(Option<&str>) -> bool,
    entry: &Entry,
) -> Vec<Entry> {
    aliases
        .iter()
        .filter(|a| matches(a.anchor.as_deref()) && !a.cond.iter().all(|n| cond.contains(n)))
        .map(|a| Entry {
            aliases: a.words.clone(),
            cond: crate::conditions::joined([cond, a.cond.as_slice()]),
            description: String::new(),
            title: entry.title.clone(),
            page: entry.page.clone(),
            url: entry.url.clone(),
            level: entry.level,
            parent: entry.parent.clone(),
        })
        .collect()
}

/// The entries of a set of pages. A page comes first, then its sections in the order of the
/// document.
pub fn entries<'a>(pages: impl IntoIterator<Item = Source<'a>>) -> Vec<Entry> {
    let mut out = Vec::new();
    for page in pages {
        let top = page
            .headings
            .iter()
            .find(|h| h.level == 1)
            .map(|h| h.id.as_str());
        let at_top = |anchor: Option<&str>| anchor.is_none() || anchor == top;
        let first = Entry {
            title: page.title.to_string(),
            page: page.title.to_string(),
            url: page.url.to_string(),
            level: 1,
            description: page.description.to_string(),
            aliases: words(page.aliases, page.cond, at_top),
            cond: page.cond.to_vec(),
            ..Entry::default()
        };
        let extra = gated_aliases(page.aliases, page.cond, at_top, &first);
        out.push(first);
        out.extend(extra);
        let mut above: Vec<&Heading> = Vec::new();
        for h in page
            .headings
            .iter()
            .filter(|h| (2..=DEEPEST).contains(&h.level) && !h.id.is_empty() && !h.tab)
        {
            while above.last().is_some_and(|p| p.level >= h.level) {
                above.pop();
            }
            let cond = crate::conditions::joined([page.cond, h.cond.as_slice()]);
            // The section above is named only when a reader of this entry sees it.
            let parent = above
                .iter()
                .rev()
                .find(|p| p.cond.iter().all(|n| cond.contains(n)))
                .map(|p| p.text.clone())
                .unwrap_or_default();
            let here = |anchor: Option<&str>| anchor == Some(h.id.as_str());
            let entry = Entry {
                title: h.text.clone(),
                page: page.title.to_string(),
                url: format!("{}#{}", page.url, h.id),
                level: h.level,
                parent,
                aliases: words(page.aliases, &cond, here),
                cond: cond.clone(),
                ..Entry::default()
            };
            let extra = gated_aliases(page.aliases, &cond, here, &entry);
            out.push(entry);
            out.extend(extra);
            above.push(h);
        }
    }
    out
}

pub(crate) fn quote(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// The index as JSON: a list of objects with `t` the title, `p` the page, `u` the address and `l`
/// the level, and when they are not empty `b` the section above, `d` the description, `a` the
/// aliases and `if` the names a reader needs.
pub fn to_json(entries: &[Entry]) -> String {
    let mut out = String::from("[");
    for (i, e) in entries.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"t\":");
        quote(&e.title, &mut out);
        out.push_str(",\"p\":");
        quote(&e.page, &mut out);
        out.push_str(",\"u\":");
        quote(&e.url, &mut out);
        out.push_str(&format!(",\"l\":{}", e.level));
        for (key, value) in [("b", &e.parent), ("d", &e.description), ("a", &e.aliases)] {
            if !value.is_empty() {
                out.push_str(&format!(",\"{key}\":"));
                quote(value, &mut out);
            }
        }
        if !e.cond.is_empty() {
            out.push_str(",\"if\":[");
            for (k, name) in e.cond.iter().enumerate() {
                if k > 0 {
                    out.push(',');
                }
                quote(name, &mut out);
            }
            out.push(']');
        }
        out.push('}');
    }
    out.push(']');
    out
}

/// The objects of a JSON array, each as it is written. The existing index is read as the objects it
/// is made of, so that a build of a part of the site keeps those of the pages it leaves.
pub fn objects(existing: &str) -> Vec<&str> {
    let mut kept: Vec<&str> = Vec::new();
    let (mut start, mut depth, mut in_string, mut escaped) = (0, 0, false, false);
    for (at, c) in existing.char_indices() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' => {
                if depth == 0 {
                    start = at;
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    kept.push(&existing[start..=at]);
                }
            }
            _ => {}
        }
    }
    kept
}

/// The address of the page of an entry: its address before the anchor.
fn page_of(url: &str) -> &str {
    url.split('#').next().unwrap_or_default()
}

/// The index of a partial build, in the order of the pages of the site as a full build writes it.
///
/// A page that was built gets its new entries.
/// A page that was not built keeps what the existing index holds for it.
/// An entry whose page is not in `order` is dropped.
/// The existing index is read as the objects it is made of, and a page is told by the address
/// before the anchor of an entry.
pub fn merge(existing: &str, order: &[String], built: &HashSet<String>, new: &[Entry]) -> String {
    let url_of = |object: &str| -> Option<String> {
        let after = &object[object.find(",\"u\":\"")? + 6..];
        let end = after.find('"')?;
        Some(page_of(&after[..end]).to_string())
    };
    let mut kept: HashMap<String, Vec<&str>> = HashMap::new();
    for object in objects(existing) {
        if let Some(url) = url_of(object) {
            kept.entry(url).or_default().push(object);
        }
    }
    let mut added: HashMap<&str, Vec<&Entry>> = HashMap::new();
    for entry in new {
        added.entry(page_of(&entry.url)).or_default().push(entry);
    }
    let mut parts: Vec<String> = Vec::new();
    for url in order {
        if built.contains(url) {
            for entry in added.get(url.as_str()).into_iter().flatten() {
                let json = to_json(std::slice::from_ref(*entry));
                parts.push(json[1..json.len() - 1].to_string());
            }
        } else {
            parts.extend(kept.get(url).into_iter().flatten().map(|o| o.to_string()));
        }
    }
    format!("[{}]", parts.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heading(level: u8, id: &str, text: &str) -> Heading {
        Heading {
            level,
            id: id.into(),
            text: text.into(),
            ..Heading::default()
        }
    }

    fn page<'a>(headings: &'a [Heading], aliases: &'a [Alias]) -> Source<'a> {
        Source {
            title: "dkt site",
            description: "Builds a site.",
            url: "/c/site/",
            headings,
            aliases,
            cond: &[],
        }
    }

    #[test]
    fn a_partial_build_keeps_the_other_pages_and_replaces_the_ones_it_built() {
        let old = "[{\"t\":\"A\",\"p\":\"A\",\"u\":\"/a/\",\"l\":1},{\"t\":\"S \\\"q\\\"\",\"p\":\"A\",\"u\":\"/a/#s\",\"l\":2},{\"t\":\"B\",\"p\":\"B\",\"u\":\"/b/\",\"l\":1}]";
        let built: HashSet<String> = ["/a/".to_string()].into();
        let new = [Entry {
            title: "New".into(),
            page: "New".into(),
            url: "/a/".into(),
            level: 1,
            ..Entry::default()
        }];
        let order = ["/a/".to_string(), "/b/".to_string()];
        let merged = merge(old, &order, &built, &new);
        assert_eq!(
            merged,
            "[{\"t\":\"New\",\"p\":\"New\",\"u\":\"/a/\",\"l\":1},{\"t\":\"B\",\"p\":\"B\",\"u\":\"/b/\",\"l\":1}]"
        );
        assert_eq!(merge("", &order, &built, &[]), "[]");
        // A page that the site no longer serves loses its entries.
        let order = ["/a/".to_string()];
        assert_eq!(
            merge(old, &order, &built, &new),
            "[{\"t\":\"New\",\"p\":\"New\",\"u\":\"/a/\",\"l\":1}]"
        );
    }

    #[test]
    fn a_page_comes_first_and_its_sections_follow_with_their_anchor() {
        let headings = [
            heading(1, "dkt-site", "dkt site"),
            heading(2, "theme", "Theme"),
            heading(3, "x", "Deep"),
            heading(5, "z", "Too deep"),
        ];
        let list = entries([page(&headings, &[])]);
        let urls: Vec<_> = list.iter().map(|e| e.url.as_str()).collect();
        assert_eq!(urls, ["/c/site/", "/c/site/#theme", "/c/site/#x"]);
        assert_eq!(list[0].level, 1);
        assert_eq!(list[0].description, "Builds a site.");
        assert_eq!(list[1].page, "dkt site");
    }

    #[test]
    fn a_section_knows_the_section_above_it() {
        let headings = [
            heading(2, "a", "A"),
            heading(3, "a1", "A one"),
            heading(3, "a2", "A two"),
            heading(2, "b", "B"),
            heading(3, "b1", "B one"),
        ];
        let list = entries([page(&headings, &[])]);
        let parents: Vec<_> = list.iter().map(|e| e.parent.as_str()).collect();
        assert_eq!(parents, ["", "", "A", "A", "", "B"]);
    }

    #[test]
    fn aliases_go_to_the_section_they_were_written_under_or_to_the_page() {
        let headings = [heading(1, "top", "dkt site"), heading(2, "theme", "Theme")];
        let aliases = [
            Alias {
                anchor: None,
                words: "above".into(),
                cond: Vec::new(),
            },
            Alias {
                anchor: Some("top".into()),
                words: "under-title".into(),
                cond: Vec::new(),
            },
            Alias {
                anchor: Some("theme".into()),
                words: "skin look".into(),
                cond: Vec::new(),
            },
        ];
        let list = entries([page(&headings, &aliases)]);
        assert_eq!(list[0].aliases, "above under-title");
        assert_eq!(list[1].aliases, "skin look");
    }

    #[test]
    fn a_heading_with_no_anchor_is_left_out() {
        let headings = [heading(2, "", "Nameless")];
        assert_eq!(entries([page(&headings, &[])]).len(), 1);
    }

    #[test]
    fn the_json_escapes_what_json_needs_and_leaves_empty_fields_out() {
        let list = vec![Entry {
            title: "a \"b\" \\ c\n".into(),
            page: "é".into(),
            url: "/u/".into(),
            level: 2,
            ..Entry::default()
        }];
        assert_eq!(
            to_json(&list),
            "[{\"t\":\"a \\\"b\\\" \\\\ c\\n\",\"p\":\"é\",\"u\":\"/u/\",\"l\":2}]"
        );
        assert_eq!(to_json(&[]), "[]");
        let full = vec![Entry {
            title: "t".into(),
            page: "p".into(),
            url: "/u/".into(),
            level: 3,
            parent: "up".into(),
            description: "d".into(),
            aliases: "x y".into(),
            cond: vec!["a".into()],
        }];
        assert_eq!(
            to_json(&full),
            "[{\"t\":\"t\",\"p\":\"p\",\"u\":\"/u/\",\"l\":3,\"b\":\"up\",\"d\":\"d\",\"a\":\"x y\",\"if\":[\"a\"]}]"
        );
    }

    #[test]
    fn the_text_under_a_block_forms_its_own_entries_with_the_full_list() {
        let gated = |level, id: &str, text: &str, cond: &[&str]| Heading {
            cond: cond.iter().map(|n| n.to_string()).collect(),
            ..heading(level, id, text)
        };
        let headings = [
            heading(1, "top", "dkt site"),
            gated(2, "secret", "Secret", &["b"]),
            heading(3, "open", "Open"),
            gated(3, "deep", "Deep", &["b", "c"]),
        ];
        let aliases = [
            Alias {
                anchor: Some("open".into()),
                words: "hidden-word".into(),
                cond: vec!["d".into()],
            },
            Alias {
                anchor: Some("open".into()),
                words: "plain-word".into(),
                cond: Vec::new(),
            },
        ];
        let page_cond = ["p".to_string()];
        let list = entries([Source {
            cond: &page_cond,
            ..page(&headings, &aliases)
        }]);
        let conds: Vec<Vec<String>> = list.iter().map(|e| e.cond.clone()).collect();
        assert_eq!(conds[0], ["p"]);
        assert_eq!(conds[1], ["p", "b"]);
        assert_eq!(conds[2], ["p"]);
        assert_eq!(
            list[2].parent, "",
            "the section above has a condition this one lacks"
        );
        assert_eq!(list[2].aliases, "plain-word");
        assert_eq!(list[3].aliases, "hidden-word");
        assert_eq!(conds[3], ["p", "d"]);
        assert_eq!(conds[4], ["p", "b", "c"]);
        assert_eq!(list[4].parent, "Secret");
    }
}
