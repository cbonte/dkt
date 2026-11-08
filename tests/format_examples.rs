//! The examples of the pages of the formats show the conversion that the formats give.

use std::path::Path;

/// The level of the first heading of a result, under the tabs that hold it.
const FIRST: usize = 4;

/// The examples of a page: for each widget of tabs whose id holds `example`, its source, its
/// Markdown and the text of its tab `Result`. The source and the Markdown are the first 2 fenced
/// blocks of the widget.
fn examples(page: &str) -> Vec<(String, String, String)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(page);
    let text = std::fs::read_to_string(&path).expect("read the page");
    let mut found = Vec::new();
    for chunk in text.split("<!-- site: widget tabs id=").skip(1) {
        let (id, rest) = chunk.split_once(" -->").expect("the end of the comment");
        let widgets = id.contains("widgets");
        if !id.contains("example") && !widgets {
            continue;
        }
        // The end of the widget is the first closing comment outside a code block: the Markdown of an
        // example may hold the comments of other widgets.
        let mut fence = 0;
        let mut kept: Vec<&str> = Vec::new();
        for line in rest.lines() {
            let ticks = line.chars().take_while(|&c| c == '`').count();
            if fence == 0 && ticks >= 3 {
                fence = ticks;
            } else if fence > 0 && ticks == fence && line.trim() == "`".repeat(fence) {
                fence = 0;
            } else if fence == 0 && line.starts_with("<!-- site: end -->") {
                break;
            }
            kept.push(line);
        }
        let body = kept.join("\n");
        let body = body.as_str();
        let mut blocks: Vec<String> = Vec::new();
        let mut open: Option<(usize, Vec<&str>)> = None;
        for line in body.lines() {
            let ticks = line.chars().take_while(|&c| c == '`').count();
            match &mut open {
                None if ticks >= 3 => open = Some((ticks, Vec::new())),
                Some((n, lines)) if ticks == *n && line.trim() == "`".repeat(*n) => {
                    blocks.push(lines.join("\n"));
                    open = None;
                }
                Some((_, lines)) => lines.push(line),
                None => {}
            }
            if blocks.len() == 2 {
                break;
            }
        }
        assert_eq!(blocks.len(), 2, "{page}, {id}: a source and its Markdown");
        // A widget cannot hold another one, so the examples of widgets have no Result tab.
        let result = if widgets {
            String::new()
        } else {
            body.split_once("\n### Result\n")
                .expect("a Result tab")
                .1
                .trim()
                .to_string()
        };
        found.push((blocks.remove(0), blocks.remove(0), result));
    }
    assert!(!found.is_empty(), "{page} holds an example");
    found
}

/// The Markdown with its headings moved under the tabs that hold it, outside the code blocks.
/// The distinct levels, shallowest first, take the levels `FIRST`, `FIRST + 1` and so on.
fn demoted(markdown: &str) -> String {
    let level_of = |line: &str| {
        let level = line.chars().take_while(|&c| c == '#').count();
        ((1..=6).contains(&level) && line[level..].starts_with(' ')).then_some(level)
    };
    let mut levels: Vec<usize> = Vec::new();
    let mut fence = 0;
    let mut lines: Vec<(String, Option<usize>)> = Vec::new();
    for line in markdown.lines() {
        let ticks = line.chars().take_while(|&c| c == '`').count();
        let mut heading = None;
        if fence == 0 && ticks >= 3 {
            fence = ticks;
        } else if fence > 0 && ticks == fence && line.trim() == "`".repeat(fence) {
            fence = 0;
        } else if fence == 0 {
            heading = level_of(line);
        }
        if let Some(level) = heading
            && !levels.contains(&level)
        {
            levels.push(level);
        }
        lines.push((line.to_string(), heading));
    }
    levels.sort_unstable();
    lines
        .into_iter()
        .map(|(line, heading)| match heading {
            Some(level) => {
                let at = levels.iter().position(|&l| l == level).unwrap_or(0);
                format!("{}{}", "#".repeat((FIRST + at).min(6)), &line[level..])
            }
            None => line,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn check(page: &str, convert: fn(&str) -> String) {
    for (source, markdown, result) in examples(page) {
        let converted = convert(&source);
        assert_eq!(converted.trim_end(), markdown, "{page}: the Markdown tab");
        if !result.is_empty() {
            assert_eq!(demoted(&markdown), result, "{page}: the Result tab");
        }
    }
}

/// The examples of a Markdown page, each with its source and its result, which must be the same
/// text.
#[test]
fn the_examples_of_markdown_are_their_own_result() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/site/02-formats/01-markdown.md");
    let text = std::fs::read_to_string(&path).expect("read the page");
    let mut count = 0;
    for chunk in text.split("<!-- site: widget tabs id=").skip(1) {
        let body = chunk
            .split_once("<!-- site: end -->")
            .expect("the end of the tabs")
            .0;
        let (_, after) = body.split_once("\n````markdown\n").expect("a source");
        let (source, rest) = after.split_once("\n````\n").expect("the end of the source");
        let result = rest.split_once("\n### Result\n").expect("a Result tab").1;
        assert_eq!(result.trim(), source.trim(), "a Markdown example");
        count += 1;
    }
    assert!(count > 0, "the page holds examples");
}

#[test]
fn the_example_of_rst_is_what_the_conversion_gives() {
    check("docs/site/02-formats/02-rst.md", |s| {
        dkt::rst::convert(s).markdown
    });
}

#[test]
fn the_example_of_asciidoc_is_what_the_conversion_gives() {
    check("docs/site/02-formats/03-asciidoc.md", |s| {
        dkt::asciidoc::convert(s).markdown
    });
}

#[test]
fn the_example_of_haproxy_is_what_the_conversion_gives() {
    check("docs/site/02-formats/05-haproxy.md", |s| {
        dkt::haproxy::convert(s).markdown
    });
}

#[test]
fn the_example_of_openapi_is_what_the_conversion_gives() {
    check("docs/site/02-formats/04-openapi.md", |s| {
        dkt::openapi::convert(s).markdown
    });
}
