//! The widths of the columns of a table on Confluence Cloud, from the text of its cells.
//!
//! The columns follow the automatic table layout of CSS 2.1.
//! The narrowest a column can be is its widest word.
//! The widest a column can be is its widest cell on 1 line.
//! When every column fits at its widest, each takes its widest.
//! Else each column takes its narrowest, and the room left goes to the columns in proportion to
//! the difference between their widest and their narrowest.
//! The widths are then scaled by 1 factor, so that the table fills the room.

use pulldown_cmark::{Event, Tag, TagEnd};

use super::settings::Width;
use crate::mermaid::vector::text;

/// Size of the text of a page, in px.
/// It is `akEditorFullPageDefaultFontSize` of `@atlaskit/editor-shared-styles`.
/// `getBaseFontSize` of `@atlaskit/renderer` gives it to a full page.
const SIZE: f64 = 16.0;

/// Space between the text of a cell and each of its sides, in px.
/// It is `tableCellPadding` of `@atlaskit/editor-common/styles/table`.
const PADDING: u32 = 8;

/// Width of the border of a cell, in px.
/// It is `tableCellBorderWidth` of `@atlaskit/editor-common/styles/table`.
/// The renderer of `@atlaskit/renderer` takes it from the width of each column.
const BORDER: u32 = 1;

/// Width of the narrowest column, in px.
/// It is `tableCellMinWidth` of `@atlaskit/editor-common/styles/table`.
/// The renderer of `@atlaskit/renderer` draws no column narrower.
const NARROWEST: u32 = 48;

/// The `data-layout` of a table.
/// The Confluence Cloud editor writes it for a table whose width it sets.
const LAYOUT: &str = "center";

/// The room a page of width `page` gives a table, in px.
///
/// The ADF table node converts the layout `default` to 760 px and `full-width` to 1800 px.
/// Source: https://developer.atlassian.com/cloud/jira/platform/apis/document/nodes/table/
fn room(page: Width) -> u32 {
    match page {
        Width::Fixed => 760,
        Width::Full => 1800,
    }
}

/// The opening of the table that starts at `at`, with the width of each column, on a page of
/// width `page`.
///
/// `data-table-width` becomes the ADF `width` of the table.
/// A colgroup in px becomes the ADF `colwidth` of each cell, as given.
/// Source: mozilla/markfluence docs/confluence/storage-format.md, "Column widths".
///
/// An explicit `data-layout` keeps Confluence from choosing a layout by the total width.
/// Source: mozilla/markfluence docs/confluence/storage-format.md, "A `<colgroup>` induces a layout".
pub fn open(events: &[Event], at: usize, page: Width) -> String {
    let room = room(page);
    let widths = fill(&columns(&bounds(events, at), room), room);
    let cols: String = widths
        .iter()
        .map(|w| format!("<col style=\"width: {w}.0px;\" />"))
        .collect();
    format!(
        "<table data-layout=\"{LAYOUT}\" data-table-width=\"{room}\"><colgroup>{cols}</colgroup><tbody>\n"
    )
}

/// The `widths` scaled by 1 factor, so that they add up to `room` px.
/// A column takes the floor of its scaled width.
/// The first column takes the px left, as the Confluence Cloud editor does.
/// Widths that add up to `room` or more stay as they are.
fn fill(widths: &[u32], room: u32) -> Vec<u32> {
    let total: u64 = widths.iter().map(|&w| u64::from(w)).sum();
    if total == 0 || total >= u64::from(room) {
        return widths.to_vec();
    }
    let mut out: Vec<u32> = widths
        .iter()
        .map(|&w| (u64::from(w) * u64::from(room) / total) as u32)
        .collect();
    out[0] += room - out.iter().sum::<u32>();
    out
}

/// The width of each column in px, from the narrowest and the widest each can be, in `room` px.
fn columns(bounds: &[(u32, u32)], room: u32) -> Vec<u32> {
    let narrowest: u32 = bounds.iter().map(|b| b.0).sum();
    let widest: u32 = bounds.iter().map(|b| b.1).sum();
    if widest <= room {
        return bounds.iter().map(|b| b.1).collect();
    }
    if narrowest >= room {
        return bounds.iter().map(|b| b.0).collect();
    }
    let left = u64::from(room - narrowest);
    let lack = u64::from(widest - narrowest);
    bounds
        .iter()
        .map(|&(n, w)| n + (u64::from(w - n) * left / lack) as u32)
        .collect()
}

/// The text of the cells read so far, in thousandths of the font size.
#[derive(Clone, Copy, Default)]
struct Measure {
    word: f64,
    line: f64,
    /// The widest word.
    narrowest: f64,
    /// The widest line.
    widest: f64,
}

impl Measure {
    fn add(&mut self, text: &str, bold: bool) {
        for c in text.chars() {
            let advance = text::letter(c, bold);
            self.line += advance;
            if c.is_whitespace() {
                self.end_word();
            } else {
                self.word += advance;
            }
        }
    }

    fn end_word(&mut self) {
        self.narrowest = self.narrowest.max(self.word);
        self.word = 0.0;
    }

    fn end_line(&mut self) {
        self.end_word();
        self.widest = self.widest.max(self.line);
        self.line = 0.0;
    }

    fn merge(&mut self, cell: &Measure) {
        self.narrowest = self.narrowest.max(cell.narrowest);
        self.widest = self.widest.max(cell.widest);
    }
}

/// The width of a column in px whose text is `thousandths` of the font size wide.
fn px(thousandths: f64) -> u32 {
    let text = (thousandths * SIZE / 1000.0).ceil() as u32;
    (text + 2 * PADDING + BORDER).max(NARROWEST)
}

/// The narrowest and the widest that each column of the table that starts at `at` can be, in px.
/// A header cell is measured in bold, as is strong text.
fn bounds(events: &[Event], at: usize) -> Vec<(u32, u32)> {
    let mut columns = match &events[at] {
        Event::Start(Tag::Table(aligns)) => vec![Measure::default(); aligns.len()],
        _ => Vec::new(),
    };
    let mut cell = Measure::default();
    let (mut head, mut strong, mut image, mut column) = (false, 0usize, 0usize, 0usize);
    for event in &events[at + 1..] {
        let bold = head || strong > 0;
        match event {
            Event::End(TagEnd::Table) => break,
            Event::Start(Tag::TableHead) => {
                head = true;
                column = 0;
            }
            Event::End(TagEnd::TableHead) => head = false,
            Event::Start(Tag::TableRow) => column = 0,
            Event::Start(Tag::TableCell) => cell = Measure::default(),
            Event::End(TagEnd::TableCell) => {
                cell.end_line();
                if column >= columns.len() {
                    columns.resize(column + 1, Measure::default());
                }
                columns[column].merge(&cell);
                column += 1;
            }
            Event::Start(Tag::Strong) => strong += 1,
            Event::End(TagEnd::Strong) => strong = strong.saturating_sub(1),
            Event::Start(Tag::Image { .. }) => image += 1,
            Event::End(TagEnd::Image) => image = image.saturating_sub(1),
            Event::Text(t) | Event::Code(t) if image == 0 => cell.add(t, bold),
            Event::InlineHtml(h) if image == 0 && !h.trim_start().starts_with("<!--") => {
                cell.add(h, bold)
            }
            Event::FootnoteReference(label) => cell.add(label, bold),
            Event::SoftBreak => cell.add(" ", bold),
            Event::HardBreak => cell.end_line(),
            _ => {}
        }
    }
    columns
        .iter()
        .map(|m| (px(m.narrowest), px(m.widest)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parser_options;
    use pulldown_cmark::Parser;

    fn bounds_of(md: &str) -> Vec<(u32, u32)> {
        let events: Vec<Event> = Parser::new_ext(md, parser_options()).collect();
        let at = events
            .iter()
            .position(|e| matches!(e, Event::Start(Tag::Table(_))))
            .unwrap();
        bounds(&events, at)
    }

    #[test]
    fn columns_that_fit_take_their_widest() {
        assert_eq!(columns(&[(48, 60), (80, 300)], 760), vec![60, 300]);
    }

    #[test]
    fn columns_that_do_not_fit_share_the_room_by_what_they_lack() {
        let widths = columns(&[(48, 48), (100, 700), (100, 400)], 760);
        assert_eq!(widths, vec![48, 100 + 341, 100 + 170]);
        assert!(widths.iter().sum::<u32>() <= 760);
    }

    #[test]
    fn columns_wider_than_the_room_keep_their_narrowest() {
        assert_eq!(columns(&[(500, 900), (400, 800)], 760), vec![500, 400]);
    }

    #[test]
    fn an_identifier_column_is_narrow_and_a_text_column_wide() {
        let long = "the text of a requirement that runs well past the width of a fixed page";
        let md =
            format!("| Id | Requirement |\n|---|---|\n| P1 | {long} {long} |\n| E2 | short |\n");
        let b = bounds_of(&md);
        assert_eq!(b[0].0, NARROWEST);
        assert_eq!(b[0].1, NARROWEST);
        let widths = columns(&b, 760);
        assert_eq!(widths[0], NARROWEST);
        assert_eq!(widths[0] + widths[1], 760);
    }

    #[test]
    fn the_widest_word_floors_a_column() {
        let b = bounds_of("| a |\n|---|\n| internationalisation x |\n");
        let word = px(text::width("internationalisation", 1000.0, false));
        assert_eq!(b[0].0, word);
        assert!(b[0].1 > b[0].0);
    }

    #[test]
    fn a_header_is_measured_in_bold() {
        let plain = bounds_of("| x |\n|---|\n| Requirements |\n")[0].1;
        let bold = bounds_of("| Requirements |\n|---|\n| x |\n")[0].1;
        assert!(bold > plain, "{bold} {plain}");
    }

    #[test]
    fn widths_are_scaled_to_fill_the_room() {
        assert_eq!(fill(&[270, 131, 338], 1800), vec![658, 319, 823]);
        assert_eq!(fill(&[48, 789, 962], 1800), vec![49, 789, 962]);
        assert_eq!(fill(&[70, 174, 481, 224], 1800), vec![134, 330, 912, 424]);
        assert_eq!(fill(&[62, 502, 772], 1800), vec![84, 676, 1040]);
        assert_eq!(fill(&[500, 400], 760), vec![500, 400]);
    }

    #[test]
    fn a_table_fills_the_room_of_its_page() {
        let md = "| a | b |\n|---|---|\n| 1 | 2 |\n";
        let events: Vec<Event> = Parser::new_ext(md, parser_options()).collect();
        assert_eq!(
            open(&events, 0, Width::Fixed),
            "<table data-layout=\"center\" data-table-width=\"760\"><colgroup><col style=\"width: 380.0px;\" /><col style=\"width: 380.0px;\" /></colgroup><tbody>\n"
        );
        assert!(
            open(&events, 0, Width::Full)
                .starts_with("<table data-layout=\"center\" data-table-width=\"1800\">")
        );
    }
}
