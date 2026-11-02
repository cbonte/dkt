//! Converts AsciiDoc, as Asciidoctor documents are written, into Markdown.
//!
//! The text is read as blocks: the title of the document and its attributes, sections, paragraphs,
//! lists, description lists, tables, source and literal blocks, quotes, admonitions, examples and
//! sidebars, images, comments, the conditions on attributes and the included files. Inline, it
//! reads the formats, the links, the references, the footnotes and the macros of keys and menus.

pub mod blocks;
pub mod include;
pub mod inline;
pub mod render;

/// The result of a conversion.
pub struct Converted {
    pub markdown: String,
    /// The title of the document, from its first line.
    pub title: Option<String>,
}

/// Converts an AsciiDoc document to Markdown.
pub fn convert(source: &str) -> Converted {
    convert_in(source, None)
}

/// Converts a document to Markdown, the files that it includes being looked for in `dir`.
pub fn convert_in(source: &str, dir: Option<&std::path::Path>) -> Converted {
    let text = match dir {
        Some(dir) => include::expand(source, dir),
        None => source.to_string(),
    };
    let lines = include::conditions(&text);
    let parsed = blocks::parse(&lines);
    let title = parsed.iter().find_map(|b| match b {
        blocks::Block::Heading { level: 1, text, .. } => Some(inline::plain(&inline::inline(
            text,
            &inline::Refs::default(),
        ))),
        _ => None,
    });
    Converted {
        markdown: crate::autowidget::wrap_tables(&render::render(&parsed)),
        title,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn md(text: &str) -> String {
        convert(text).markdown
    }

    #[test]
    fn the_title_and_the_sections_take_their_levels() {
        let c = convert("= Guide\nAda\n\nIntro.\n\n== Part\n\n=== Detail\n\nText.\n");
        assert_eq!(c.title.as_deref(), Some("Guide"));
        assert!(c.markdown.starts_with("# Guide\n"), "{}", c.markdown);
        assert!(
            c.markdown.contains("## Part\n\n### Detail"),
            "{}",
            c.markdown
        );
    }

    #[test]
    fn the_formats_of_the_text_are_converted() {
        let out = md("A *strong*, an _em_, `code`, **un**constrained, #marked#, H~2~O and x^2^.\n");
        assert!(
            out.contains("A **strong**, an *em*, `code`, **un**constrained"),
            "{out}"
        );
        assert!(
            out.contains("<mark>marked</mark>, H<sub>2</sub>O and x<sup>2</sup>."),
            "{out}"
        );
    }

    #[test]
    fn a_word_with_underscores_and_a_lone_star_stay_text() {
        let out = md("The snake_case_name and 2 * 3 * 4 stay.\n");
        assert!(out.contains("snake_case_name and 2 * 3 * 4"), "{out}");
    }

    #[test]
    fn links_and_references_are_resolved() {
        let out = md(
            "= Top\n\n[[where]]\n== Here\n\nSee <<where>>, <<where,the place>>, https://example.org[a link], https://example.org/x and link:guide.adoc#part[the guide].\n",
        );
        assert!(
            out.contains("[Here](#here), [the place](#here), [a link](https://example.org), <https://example.org/x> and [the guide](guide.adoc#part)"),
            "{out}"
        );
    }

    #[test]
    fn attributes_are_replaced_where_they_stand() {
        let out = md(
            "= Doc\n:product: Dkt\n\n{product} reads it.\n\n:product: Other\n\n{product} too, {missing} stays.\n",
        );
        assert!(out.contains("Dkt reads it."), "{out}");
        assert!(out.contains("Other too, {missing} stays."), "{out}");
    }

    #[test]
    fn a_source_block_is_a_fenced_block_and_a_listing_keeps_its_text() {
        let out = md("[source,rust]\n----\nlet a = *b* + {x};\n----\n\n....\nplain\n....\n");
        assert!(out.contains("```rust\nlet a = *b* + {x};\n```"), "{out}");
        assert!(out.contains("```\nplain\n```"), "{out}");
    }

    #[test]
    fn lists_keep_their_nesting_numbers_and_tasks() {
        let out =
            md("* one\n** two\n* three\n\ntext\n\n3. a\n4. b\n\ntext\n\n* [x] done\n* [ ] open\n");
        assert!(out.contains("- one\n  - two\n- three"), "{out}");
        assert!(out.contains("3. a\n4. b"), "{out}");
        assert!(out.contains("- [x] done\n- [ ] open"), "{out}");
    }

    #[test]
    fn what_a_continuation_attaches_stays_in_its_item() {
        let out = md("* one\n+\nmore text\n+\n----\ncode\n----\n* two\n");
        assert!(
            out.contains("- one\n\n  more text\n\n  ```\n  code\n  ```\n- two"),
            "{out}"
        );
    }

    #[test]
    fn admonitions_become_alerts() {
        let out = md("NOTE: Careful.\n\n[WARNING]\n====\nVery careful.\n====\n");
        assert!(out.contains("> [!NOTE]\n> Careful."), "{out}");
        assert!(out.contains("> [!WARNING]\n> Very careful."), "{out}");
    }

    #[test]
    fn a_table_is_a_markdown_table_with_a_header() {
        let out = md("[cols=\"1,2\",options=\"header\"]\n|===\n|Name |Role\n|Ada |A \\| b\n|===\n");
        assert!(
            out.contains("| Name | Role |\n| --- | --- |\n| Ada | A \\| b |"),
            "{out}"
        );
    }

    #[test]
    fn a_table_without_a_header_gets_an_empty_one() {
        let out = md("|===\n|a |b\n|c |d\n|===\n");
        assert!(
            out.contains("|  |  |\n| --- | --- |\n| a | b |\n| c | d |"),
            "{out}"
        );
    }

    #[test]
    fn a_quote_an_image_and_a_footnote_are_written() {
        let out = md(
            "[quote, Ada, Notes]\n____\nWords.\n____\n\n.A view\nimage::view.png[View]\n\nText.footnote:[A note.]\n",
        );
        assert!(out.contains("> Words.\n>\n> -- Ada, Notes"), "{out}");
        assert!(out.contains("![View](view.png \"A view\")"), "{out}");
        assert!(out.contains("Text.[^1]"), "{out}");
        assert!(out.trim_end().ends_with("[^1]: A note."), "{out}");
    }

    #[test]
    fn a_description_list_is_a_list_of_bold_terms() {
        let out = md("CPU:: The processor.\nRAM:: The memory.\n");
        assert!(
            out.contains("- **CPU**: The processor.\n- **RAM**: The memory."),
            "{out}"
        );
    }

    #[test]
    fn a_hard_break_and_a_comment_are_handled() {
        let out = md("one +\ntwo\n\n// gone\n\n////\nblock\n////\nend\n");
        assert!(out.contains("one\\\ntwo"), "{out}");
        assert!(!out.contains("gone") && !out.contains("block"), "{out}");
    }

    #[test]
    fn an_unset_condition_leaves_its_lines_out() {
        let out = md(
            ":flag:\n\nifdef::flag[]\nshown\nendif::[]\n\nifndef::flag[]\nhidden\nendif::[]\n\nifdef::other[one line]\n",
        );
        assert!(out.contains("shown"), "{out}");
        assert!(
            !out.contains("hidden") && !out.contains("one line"),
            "{out}"
        );
    }

    #[test]
    fn a_macro_of_keys_and_a_menu_are_written() {
        let out = md("Press kbd:[Ctrl+C], btn:[OK] and menu:File[Save > Save As].\n");
        assert!(
            out.contains(
                "<kbd>Ctrl</kbd>+<kbd>C</kbd>, **OK** and **File** > **Save** > **Save As**."
            ),
            "{out}"
        );
    }

    #[test]
    fn an_example_and_a_sidebar_are_quotes_with_their_title() {
        let out = md(".Sample\n====\nbody\n====\n");
        assert!(out.contains("> **Sample**\n>\n> body"), "{out}");
    }

    #[test]
    fn a_reference_to_a_file_keeps_its_name_and_a_title_keeps_no_caption() {
        let out = md(
            "See xref:other.adoc[Other] and <<other.adoc#part,Part>>.\n\n.Ignored\n== Section\n",
        );
        assert!(
            out.contains("[Other](other.adoc) and [Part](other.adoc#part)"),
            "{out}"
        );
        assert!(!out.contains("Ignored"), "{out}");
    }

    #[test]
    fn a_value_that_goes_on_over_lines_and_a_test_on_attributes_are_read() {
        let out = md(
            ":multi: first \\\nsecond\n:count: 3\n\n{multi}\n\nifeval::[{count} > 2]\nbig\nendif::[]\n\nifeval::[{count} < 2]\nsmall\nendif::[]\n\nifeval::[\"{multi}\" == \"first second\"]\nsame\nendif::[]\n",
        );
        assert!(out.contains("first second"), "{out}");
        assert!(
            out.contains("big") && out.contains("same") && !out.contains("small"),
            "{out}"
        );
    }

    #[test]
    fn subs_replaces_the_attributes_of_a_listing_and_hardbreaks_keeps_the_lines() {
        let out = md(
            ":v: 2\n\n[source,sh,subs=\"attributes\"]\n----\nget {v}\n----\n\n[%hardbreaks]\none\ntwo\nthree\n",
        );
        assert!(out.contains("```sh\nget 2\n```"), "{out}");
        assert!(out.contains("one\\\ntwo\\\nthree"), "{out}");
    }

    #[test]
    fn a_formula_and_a_media_macro_are_written() {
        let out = md(
            "Inline stem:[x^2] and latexmath:[y].\n\n[stem]\n++++\na + b\n++++\n\nvideo::clip.mp4[]\n\nvideo::abc123[youtube]\n",
        );
        assert!(out.contains("Inline $x^2$ and $y$."), "{out}");
        assert!(out.contains("```math\na + b\n```"), "{out}");
        assert!(out.contains("[video](clip.mp4)"), "{out}");
        assert!(
            out.contains("[video](https://www.youtube.com/watch?v=abc123)"),
            "{out}"
        );
    }

    #[test]
    fn a_cell_that_holds_blocks_keeps_its_lines() {
        let out = md("[cols=\"1a,1\"]\n|===\n|* one\n* two\n|text\n|===\n");
        assert!(
            out.contains("\u{2022} one<br>\u{2022} two | text |"),
            "{out}"
        );
    }

    #[test]
    fn a_tabs_block_is_a_tabs_widget_under_the_last_heading() {
        let out = md(
            "= Install\n\n== Steps\n\n[tabs]\n====\nLinux::\n+\nRun it.\n\nmacOS::\n+\nBrew.\n====\n",
        );
        assert!(out.contains("<!-- site: widget tabs -->\n\n### Linux\n\nRun it.\n\n### macOS\n\nBrew.\n\n<!-- site: end -->"), "{out}");
    }
}
