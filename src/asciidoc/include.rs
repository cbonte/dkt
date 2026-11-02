//! What is settled before the blocks are read: the included files and the conditions on
//! attributes.

use std::collections::HashMap;
use std::path::Path;

/// How many files an include may reach through other includes.
const DEPTH: usize = 8;

/// The text with each `include::` of a file that can be read replaced by what the file holds.
/// A file that cannot be read leaves its line as it was.
pub fn expand(source: &str, dir: &Path) -> String {
    expand_at(source, dir, 0)
}

fn expand_at(source: &str, dir: &Path, depth: usize) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in source.lines() {
        let Some((name, options)) = include_line(line) else {
            out.push(line.to_string());
            continue;
        };
        let read = (depth < DEPTH)
            .then(|| {
                let path = dir.join(&name);
                std::fs::read_to_string(&path).ok().map(|t| (t, path))
            })
            .flatten();
        let Some((text, path)) = read else {
            out.push(line.to_string());
            continue;
        };
        let parent = path.parent().unwrap_or(dir);
        let chosen = cut(&text, &options);
        let offset = options
            .iter()
            .find(|(k, _)| k == "leveloffset")
            .and_then(|(_, v)| v.parse::<i64>().ok())
            .unwrap_or(0);
        let inner = expand_at(&chosen, parent, depth + 1);
        out.extend(inner.lines().map(|l| shift(l, offset)));
    }
    out.join("\n")
}

/// The file and the options of an `include::file[options]` line.
fn include_line(line: &str) -> Option<(String, Vec<(String, String)>)> {
    let rest = line.trim_end().strip_prefix("include::")?;
    let open = rest.find('[')?;
    let inner = rest[open + 1..].strip_suffix(']')?;
    let options = inner
        .split(',')
        .filter_map(|o| o.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().trim_matches('"').to_string()))
        .collect();
    Some((rest[..open].to_string(), options))
}

/// A title line moved by `offset` levels.
fn shift(line: &str, offset: i64) -> String {
    if offset == 0 {
        return line.to_string();
    }
    let level = line.chars().take_while(|&c| c == '=').count();
    if level == 0 || !line[level..].starts_with(' ') {
        return line.to_string();
    }
    let moved = (level as i64 + offset).clamp(1, 6) as usize;
    format!("{}{}", "=".repeat(moved), &line[level..])
}

/// The part of a text that the options of an include select: its lines, or its tagged regions.
/// The lines that mark a tag are left out.
fn cut(text: &str, options: &[(String, String)]) -> String {
    let get = |name: &str| {
        options
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    };
    let mut lines: Vec<&str> = text.lines().collect();
    if let Some(ranges) = get("lines") {
        let total = lines.len();
        let mut keep = vec![false; total];
        for range in ranges.split([';', ',']) {
            let (from, to) = match range.split_once("..") {
                Some((a, b)) => (a.trim().parse::<usize>().ok(), b.trim().parse::<i64>().ok()),
                None => {
                    let n = range.trim().parse::<usize>().ok();
                    (n, n.map(|n| n as i64))
                }
            };
            let Some(from) = from else { continue };
            let to = match to {
                Some(t) if t < 0 => total,
                Some(t) => t as usize,
                None => total,
            };
            for slot in keep
                .iter_mut()
                .take(to.min(total))
                .skip(from.saturating_sub(1))
            {
                *slot = true;
            }
        }
        lines = lines
            .iter()
            .zip(keep)
            .filter_map(|(l, k)| k.then_some(*l))
            .collect();
    }
    let wanted: Vec<&str> = get("tag")
        .into_iter()
        .chain(get("tags").into_iter().flat_map(|t| t.split([';', ','])))
        .collect();
    let mut active = wanted.is_empty();
    let mut out = Vec::new();
    for line in lines {
        let t = line.trim();
        if let Some(name) = tag_of(t, "tag::") {
            if wanted.contains(&name) {
                active = true;
            }
            continue;
        }
        if let Some(name) = tag_of(t, "end::") {
            if wanted.contains(&name) {
                active = false;
            }
            continue;
        }
        if active {
            out.push(line);
        }
    }
    out.join("\n")
}

/// The name of a tag from a comment line such as `// tag::name[]`.
fn tag_of<'a>(line: &'a str, kind: &str) -> Option<&'a str> {
    let rest = line.strip_prefix("//")?.trim_start().strip_prefix(kind)?;
    rest.strip_suffix("[]")
}

/// The lines of a text with the conditions settled: `ifdef`, `ifndef` and `ifeval` keep or leave
/// out the lines up to their `endif`, by the attributes that the text sets. An attribute whose
/// value goes on with a `\` at the end of a line is one line.
pub fn conditions(text: &str) -> Vec<String> {
    let mut defined: HashMap<String, String> = HashMap::new();
    // For each open condition, whether its lines are kept.
    let mut stack: Vec<bool> = Vec::new();
    let mut out = Vec::new();
    let mut lines = text.lines();
    while let Some(raw) = lines.next() {
        let mut line = raw.to_string();
        while line.starts_with(':') && line.ends_with(" \\") {
            line.truncate(line.len() - 2);
            match lines.next() {
                Some(next) => {
                    line.push(' ');
                    line.push_str(next.trim());
                }
                None => break,
            }
        }
        let t = line.trim_end();
        let on = stack.iter().all(|&k| k);
        if let Some((kind, names, all, inline)) = condition(t) {
            let kept = match kind {
                "ifdef" => holds(&names, &defined, all, true),
                "ifndef" => holds(&names, &defined, all, false),
                _ => evaluate(&names.join(","), &defined),
            };
            match inline {
                Some(text) => {
                    if on && kept {
                        out.push(text);
                    }
                }
                None => stack.push(kept),
            }
            continue;
        }
        if t.starts_with("endif::") && t.ends_with("[]") {
            stack.pop();
            continue;
        }
        if !on {
            continue;
        }
        if let Some(rest) = t.strip_prefix(':')
            && let Some((name, value)) = rest.split_once(':')
        {
            let unset = name.starts_with('!') || name.ends_with('!');
            let name = name.trim_start_matches('!').trim_end_matches('!');
            if !name.is_empty() && (value.is_empty() || value.starts_with(' ')) {
                if unset {
                    defined.remove(name);
                } else {
                    defined.insert(name.to_string(), value.trim().to_string());
                }
            }
        }
        out.push(line);
    }
    out
}

/// Whether the test of an `ifeval` holds, `{count} > 1` with the attributes in place. A test that
/// cannot be read holds.
fn evaluate(test: &str, defined: &HashMap<String, String>) -> bool {
    let test = super::inline::substitute(test, defined);
    for op in ["==", "!=", "<=", ">=", "<", ">"] {
        let Some((left, right)) = test.split_once(op) else {
            continue;
        };
        let clean = |s: &str| s.trim().trim_matches(['"', '\'']).to_string();
        let (left, right) = (clean(left), clean(right));
        let order = match (left.parse::<f64>(), right.parse::<f64>()) {
            (Ok(a), Ok(b)) => a.partial_cmp(&b),
            _ => Some(left.cmp(&right)),
        };
        let Some(order) = order else {
            return true;
        };
        return match op {
            "==" => order.is_eq(),
            "!=" => order.is_ne(),
            "<=" => order.is_le(),
            ">=" => order.is_ge(),
            "<" => order.is_lt(),
            _ => order.is_gt(),
        };
    }
    true
}

/// The kind, the names, whether they are all needed and the text of a one line form of a
/// condition, `ifdef::name[]`.
fn condition(line: &str) -> Option<(&str, Vec<String>, bool, Option<String>)> {
    for kind in ["ifdef", "ifndef", "ifeval"] {
        let Some(rest) = line.strip_prefix(kind).and_then(|r| r.strip_prefix("::")) else {
            continue;
        };
        let open = rest.find('[')?;
        let inner = rest[open + 1..].strip_suffix(']')?;
        if kind == "ifeval" {
            return Some((kind, vec![inner.to_string()], false, None));
        }
        let names = rest[..open]
            .split([',', '+'])
            .map(|n| n.trim().to_string())
            .collect();
        let all = rest[..open].contains('+');
        let inline = (!inner.is_empty()).then(|| inner.to_string());
        return Some((kind, names, all, inline));
    }
    None
}

/// Whether a condition holds. `ifdef` needs any of its names set, or all of them when they are
/// joined by `+`. `ifndef` needs any of them unset, or all of them when they are joined by `+`.
fn holds(names: &[String], defined: &HashMap<String, String>, all: bool, set: bool) -> bool {
    let is = |n: &String| defined.contains_key(n) == set;
    if all {
        names.iter().all(is)
    } else {
        names.iter().any(is)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_tags_and_level_offsets_select_and_move_what_is_included() {
        let text = "= Included\none\ntwo\n// tag::part[]\nthree\n// end::part[]\nfour\n";
        let options = |k: &str, v: &str| vec![(k.to_string(), v.to_string())];
        assert_eq!(cut(text, &options("lines", "2..3")), "one\ntwo");
        assert_eq!(cut(text, &options("tag", "part")), "three");
        assert_eq!(cut(text, &[]), "= Included\none\ntwo\nthree\nfour");
        assert_eq!(shift("== Part", 1), "=== Part");
        assert_eq!(shift("==== Part", -2), "== Part");
        assert_eq!(shift("text", 1), "text");
    }

    #[test]
    fn a_condition_keeps_its_lines_by_the_attributes_set_before_it() {
        let out =
            conditions(":a:\nifdef::a[]\nyes\nifndef::a[]\nno\nendif::[]\nendif::[]\nafter\n");
        assert_eq!(out, [":a:", "yes", "after"]);
    }
}
