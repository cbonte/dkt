//! The contrast between the colours of a site, which a reader needs to read it.

use std::collections::BTreeMap;

/// The lowest ratio of contrast for text that WCAG 2.1 level AA accepts.
pub const MINIMUM: f64 = 4.5;

/// A colour written as `#rgb`, `#rrggbb` or `rgb(r, g, b)`, in 3 numbers from 0 to 255.
fn parse(text: &str) -> Option<[f64; 3]> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix('#') {
        let digits: Vec<u8> = hex
            .chars()
            .map(|c| c.to_digit(16).map(|d| d as u8))
            .collect::<Option<_>>()?;
        return match digits.len() {
            3 => Some([0, 1, 2].map(|i| f64::from(digits[i] * 17))),
            6 => Some([0, 2, 4].map(|i| f64::from(digits[i] * 16 + digits[i + 1]))),
            _ => None,
        };
    }
    let inner = text.strip_prefix("rgb(")?.strip_suffix(')')?;
    let parts: Vec<f64> = inner
        .split([',', ' '])
        .filter(|p| !p.is_empty())
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    (parts.len() == 3 && parts.iter().all(|v| (0.0..=255.0).contains(v)))
        .then(|| [parts[0], parts[1], parts[2]])
}

/// The relative luminance of a colour, as WCAG 2.1 defines it.
fn luminance(rgb: [f64; 3]) -> f64 {
    let [r, g, b] = rgb.map(|v| {
        let v = v / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The ratio of contrast between 2 colours, none when one is not a colour this module reads.
pub fn ratio(a: &str, b: &str) -> Option<f64> {
    let (la, lb) = (luminance(parse(a)?), luminance(parse(b)?));
    let (light, dark) = if la > lb { (la, lb) } else { (lb, la) };
    Some((light + 0.05) / (dark + 0.05))
}

/// The variables that a block of a style sheet declares: `--name: value;`.
fn declarations(block: &str) -> BTreeMap<String, String> {
    block
        .split(';')
        .filter_map(|d| {
            let (name, value) = d.split_once(':')?;
            let name = name.trim().strip_prefix("--")?;
            Some((name.to_string(), value.trim().to_string()))
        })
        .collect()
}

/// The text inside the braces that follow the first occurrence of `selector`.
fn block<'a>(css: &'a str, selector: &str) -> Option<&'a str> {
    let at = css.find(selector)? + selector.len();
    // A selector may end with the brace that opens its block.
    let rest = if selector.ends_with('{') {
        &css[at - 1..]
    } else {
        &css[at..]
    };
    let open = rest.find('{')?;
    let close = rest[open..].find('}')? + open;
    Some(&rest[open + 1..close])
}

/// The colours that a style sheet gives a theme: the light ones, and the dark ones.
pub fn defaults(css: &str) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let light = block(css, ":root {").map(declarations).unwrap_or_default();
    let dark = block(css, ":root[data-theme=\"dark\"]")
        .map(declarations)
        .unwrap_or_default();
    (light, dark)
}

/// The pairs of colours that text sits on, as the foreground and the ground.
const PAIRS: [(&str, &str); 7] = [
    ("fg", "bg"),
    ("soft", "bg"),
    ("muted", "bg"),
    ("link", "bg"),
    ("fg", "surface"),
    ("muted", "surface"),
    ("accent", "accent-bg"),
];

/// The pairs of an appearance whose contrast is too low, among those that involve a colour that
/// the site sets. `site` holds the colours of the site, and `theme` those of the theme.
pub fn low(
    appearance: &str,
    site: &BTreeMap<String, String>,
    theme: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut out = Vec::new();
    // Links have the colour of the accent unless the site gives them another one.
    let site_color = |name: &str| {
        site.get(name).or_else(|| {
            if name == "link" {
                site.get("accent")
            } else {
                None
            }
        })
    };
    for (fg, bg) in PAIRS {
        if site_color(fg).is_none() && site_color(bg).is_none() {
            continue;
        }
        let pick = |name: &str| site_color(name).or_else(|| theme.get(name));
        let (Some(a), Some(b)) = (pick(fg), pick(bg)) else {
            continue;
        };
        if let Some(r) = ratio(a, b)
            && r < MINIMUM
        {
            out.push(format!(
                "{appearance}: {fg} {a} on {bg} {b} has a contrast of {r:.1}, under {MINIMUM}"
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_on_white_is_the_widest_contrast() {
        let r = ratio("#000", "#ffffff").unwrap();
        assert!((r - 21.0).abs() < 0.01, "{r}");
        assert!((ratio("rgb(255, 255, 255)", "#fff").unwrap() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_grey_on_white_is_a_known_ratio() {
        let r = ratio("#767676", "#ffffff").unwrap();
        assert!((r - 4.54).abs() < 0.02, "{r}");
    }

    #[test]
    fn a_colour_that_is_not_read_gives_no_ratio() {
        assert!(ratio("red", "#fff").is_none());
        assert!(ratio("#12", "#fff").is_none());
        assert!(ratio("rgb(1, 2)", "#fff").is_none());
    }

    #[test]
    fn the_variables_of_a_style_sheet_are_read() {
        let css = ":root { --bg: #fff; --fg: #111; --mono: ui-monospace; }\n:root[data-theme=\"dark\"] { --bg: #000; }";
        let (light, dark) = defaults(css);
        assert_eq!(light["bg"], "#fff");
        assert_eq!(light["fg"], "#111");
        assert_eq!(dark["bg"], "#000");
    }

    #[test]
    fn a_link_takes_the_colour_of_the_accent_the_site_sets() {
        let theme = BTreeMap::from([
            ("bg".to_string(), "#ffffff".to_string()),
            ("link".to_string(), "#000000".to_string()),
        ]);
        let site = BTreeMap::from([("accent".to_string(), "#dddddd".to_string())]);
        let found = low("light", &site, &theme);
        assert!(
            found.iter().any(|f| f.contains("link #dddddd on bg")),
            "{found:?}"
        );
    }

    #[test]
    fn only_the_pairs_that_the_site_touches_are_reported() {
        let theme = BTreeMap::from([
            ("bg".to_string(), "#ffffff".to_string()),
            ("fg".to_string(), "#111111".to_string()),
            ("muted".to_string(), "#aaaaaa".to_string()),
        ]);
        // The theme's own muted grey is low, and the site did not choose it.
        assert!(low("light", &BTreeMap::new(), &theme).is_empty());
        let site = BTreeMap::from([("bg".to_string(), "#eeeeee".to_string())]);
        let found = low("light", &site, &theme);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("muted #aaaaaa on bg #eeeeee"));
    }
}
