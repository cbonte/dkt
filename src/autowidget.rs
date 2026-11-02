//! The widgets that a conversion picks by itself, written as the comments that the site reads.
//!
//! GitHub and the terminal ignore the comments, so the Markdown keeps its plain look there.

/// The most rows of a table that a page shows as they are.
/// A table with more gets a filter.
const ROWS: usize = 10;

/// Whether a line is the row of dashes under the header of a table.
fn separator(line: &str) -> bool {
    let cells: Vec<&str> = line
        .trim()
        .strip_prefix('|')
        .and_then(|l| l.strip_suffix('|'))
        .map(|l| l.split('|').collect())
        .unwrap_or_default();
    !cells.is_empty()
        && cells.iter().all(|c| {
            let c = c.trim();
            !c.is_empty() && c.trim_matches(':').chars().all(|ch| ch == '-') && c.contains('-')
        })
}

/// The Markdown with each table of more than `ROWS` rows between the comments of a `table` widget.
/// A table in a code block, in a quote, in a list or in another widget stays as it is.
pub fn wrap_tables(markdown: &str) -> String {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut fence = 0;
    let mut widgets = 0;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let ticks = line.chars().take_while(|&c| c == '`').count();
        if fence == 0 && ticks >= 3 {
            fence = ticks;
        } else if fence > 0 && ticks == fence && line.trim() == "`".repeat(fence) {
            fence = 0;
        } else if fence == 0 {
            if line.starts_with("<!-- site: widget ") {
                widgets += 1;
            } else if line.starts_with("<!-- site: end -->") && widgets > 0 {
                widgets -= 1;
            }
        }
        let starts = fence == 0
            && widgets == 0
            && line.starts_with('|')
            && lines.get(i + 1).is_some_and(|next| separator(next))
            && out.last().is_none_or(|prev| prev.is_empty());
        if !starts {
            out.push(line.to_string());
            i += 1;
            continue;
        }
        let end = (i..lines.len())
            .find(|&j| !lines[j].starts_with('|'))
            .unwrap_or(lines.len());
        let rows = end - i - 2;
        if rows > ROWS {
            out.push("<!-- site: widget table -->".to_string());
            out.push(String::new());
            out.extend(lines[i..end].iter().map(|l| l.to_string()));
            out.push(String::new());
            out.push("<!-- site: end -->".to_string());
        } else {
            out.extend(lines[i..end].iter().map(|l| l.to_string()));
        }
        i = end;
    }
    let mut text = out.join("\n");
    if markdown.ends_with('\n') {
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: usize) -> String {
        let mut text = String::from("| a | b |\n| --- | --- |\n");
        for n in 0..rows {
            text.push_str(&format!("| {n} | x |\n"));
        }
        text
    }

    #[test]
    fn a_long_table_is_a_widget() {
        let md = format!("Text.\n\n{}\nAfter.\n", table(ROWS + 1));
        let out = wrap_tables(&md);
        assert!(
            out.contains("<!-- site: widget table -->\n\n| a | b |"),
            "{out}"
        );
        assert!(
            out.contains(&format!("| {ROWS} | x |\n\n<!-- site: end -->\n\nAfter.")),
            "{out}"
        );
    }

    #[test]
    fn a_table_of_the_most_rows_stays_as_it_is() {
        let md = format!("{}\nAfter.\n", table(ROWS));
        assert_eq!(wrap_tables(&md), md);
    }

    #[test]
    fn a_table_in_a_code_block_or_a_widget_stays_as_it_is() {
        let code = format!("```\n{}```\n", table(ROWS + 2));
        assert_eq!(wrap_tables(&code), code);
        let tabs = format!(
            "<!-- site: widget tabs -->\n\n### One\n\n{}\n<!-- site: end -->\n",
            table(ROWS + 2)
        );
        assert_eq!(wrap_tables(&tabs), tabs);
        let quote = format!("> {}", table(ROWS + 2).replace('\n', "\n> "));
        assert_eq!(wrap_tables(&quote), quote);
    }

    #[test]
    fn a_text_without_table_is_unchanged() {
        assert_eq!(
            wrap_tables("One.\n\nTwo | three\n"),
            "One.\n\nTwo | three\n"
        );
        assert_eq!(wrap_tables(""), "");
    }
}
