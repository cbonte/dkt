//! LaTeX formulas written as MathML, which a browser draws with no script.

use pulldown_latex::config::DisplayMode;
use pulldown_latex::{Parser, RenderConfig, Storage, push_mathml};

use crate::escape::html;

/// The MathML of `latex`, on its own line when `block`. A formula that cannot be read comes back
/// as its text in code, so that nothing is lost.
pub fn mathml(latex: &str, block: bool) -> String {
    // GitHub also writes a formula between backticks, `$`x`$`, so that Markdown leaves it alone.
    let latex = latex
        .strip_prefix('`')
        .and_then(|l| l.strip_suffix('`'))
        .unwrap_or(latex);
    let storage = Storage::new();
    let parser = Parser::new(latex, &storage);
    let config = RenderConfig {
        display_mode: if block {
            DisplayMode::Block
        } else {
            DisplayMode::Inline
        },
        annotation: Some(latex),
        ..RenderConfig::default()
    };
    let mut out = String::new();
    match push_mathml(&mut out, parser, config) {
        Ok(()) if !out.is_empty() => out,
        _ => format!("<code>{}</code>", html(latex)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_formula_is_mathml_and_a_block_is_displayed() {
        let inline = mathml("a^2 + b^2", false);
        assert!(inline.starts_with("<math"), "{inline}");
        assert!(inline.contains("<msup>"), "{inline}");
        assert!(!inline.contains("display=\"block\""), "{inline}");
        assert!(mathml("x", true).contains("display=\"block\""));
    }

    #[test]
    fn a_formula_between_backticks_loses_them() {
        let out = mathml("`x_1`", false);
        assert!(out.contains("<msub>") && !out.contains('`'), "{out}");
    }

    #[test]
    fn the_source_stays_in_the_annotation() {
        assert!(mathml("\\frac{1}{2}", false).contains("\\frac{1}{2}"));
    }
}
