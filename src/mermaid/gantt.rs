//! Gantt charts: parsing, dates and durations, and the drawing in the terminal.
//!
//! A time is a count of milliseconds since 1970-01-01 at 00:00, without a time zone.

use std::collections::HashMap;

use super::canvas::tint;
use super::graph::label_lines;
use crate::model::{Line, Segment};
use crate::options::RenderOptions;
use crate::wrap::display_width;

/// Milliseconds in a second, a minute, an hour, a day and a week.
const SECOND: i64 = 1000;
const MINUTE: i64 = 60 * SECOND;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const WEEK: i64 = 7 * DAY;

/// The `dateFormat` that Mermaid reads when the chart sets none.
const DEFAULT_DATE: &str = "YYYY-MM-DD";
/// The `axisFormat` that Mermaid writes when the chart sets none.
const DEFAULT_AXIS: &str = "%Y-%m-%d";

/// The tags of a task that change its look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Tags {
    pub(super) done: bool,
    pub(super) active: bool,
    pub(super) crit: bool,
    pub(super) milestone: bool,
}

/// What a task stands for, which gives it its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Task,
    Done,
    Active,
    Crit,
    Milestone,
}

impl Tags {
    /// `crit` first, then `done`, then `active`, then `milestone`, else a plain task.
    pub(super) fn role(self) -> Role {
        if self.crit {
            Role::Crit
        } else if self.done {
            Role::Done
        } else if self.active {
            Role::Active
        } else if self.milestone {
            Role::Milestone
        } else {
            Role::Task
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Task {
    /// The lines of the name, a `<br>` starting a new one.
    pub(super) name: Vec<String>,
    pub(super) start: i64,
    pub(super) end: i64,
    pub(super) tags: Tags,
    /// The row of the task in its section, from 0.
    pub(super) row: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Section {
    /// The lines of the name, empty for the tasks before the first `section`.
    pub(super) name: Vec<String>,
    pub(super) tasks: Vec<Task>,
    /// Rows that the tasks take.
    pub(super) rows: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Gantt {
    pub(super) title: Vec<String>,
    /// The `axisFormat`, a pattern of `strftime`.
    pub(super) axis: String,
    pub(super) sections: Vec<Section>,
}

impl Gantt {
    /// The first start and the last end of the tasks, at least a minute apart.
    pub(super) fn span(&self) -> (i64, i64) {
        let tasks = || self.sections.iter().flat_map(|s| &s.tasks);
        let lo = tasks().map(|t| t.start).min().unwrap_or(0);
        let hi = tasks().map(|t| t.end).max().unwrap_or(0);
        (lo, hi.max(lo + MINUTE))
    }
}

/// Where a task starts, as written.
enum Start {
    At(i64),
    /// After the latest end of these tasks.
    After(Vec<String>),
    /// At the end of the task written before.
    Previous,
}

/// Where a task ends, as written.
enum End {
    At(i64),
    /// At the earliest start of these tasks.
    Until(Vec<String>),
    /// A length of time after the start.
    Lasts(Length),
}

/// A length of time: fixed, or a count of calendar months.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Length {
    Millis(i64),
    Months(i64),
}

struct Raw {
    name: Vec<String>,
    section: usize,
    id: Option<String>,
    tags: Tags,
    start: Start,
    end: End,
}

/// The days that `excludes` leaves out.
#[derive(Default)]
struct Excludes {
    weekdays: [bool; 7],
    dates: Vec<i64>,
}

impl Excludes {
    fn read(&mut self, rest: &str, format: &str) -> Option<()> {
        for word in rest
            .split([',', ' '])
            .map(str::trim)
            .filter(|w| !w.is_empty())
        {
            let lower = word.to_ascii_lowercase();
            if lower == "weekends" {
                self.weekdays[0] = true;
                self.weekdays[6] = true;
            } else if let Some(day) = DAY_NAMES.iter().position(|d| d.eq_ignore_ascii_case(word)) {
                self.weekdays[day] = true;
            } else {
                self.dates.push(date(word, format)?.div_euclid(DAY));
            }
        }
        Some(())
    }

    fn excluded(&self, day: i64) -> bool {
        self.weekdays[weekday(day)] || self.dates.contains(&day)
    }

    fn is_empty(&self) -> bool {
        !self.weekdays.contains(&true) && self.dates.is_empty()
    }
}

/// Keywords of a gantt chart that change nothing in its drawing.
const IGNORED: [&str; 10] = [
    "todayMarker",
    "weekday",
    "tickInterval",
    "includes",
    "topAxis",
    "click",
    "accTitle",
    "accDescr",
    "accTitle:",
    "accDescr:",
];

/// Parses a `gantt` block. `None` for another diagram type, for a line that is not gantt syntax,
/// for a date or a length that does not read, and for a chart without a task.
pub(super) fn parse(src: &str) -> Option<Gantt> {
    let mut lines = src
        .lines()
        .map(|l| l.trim().trim_end_matches(';').trim_end())
        .filter(|l| !l.is_empty() && !l.starts_with("%%"));
    if lines.next()? != "gantt" {
        return None;
    }
    let mut title = Vec::new();
    let mut format = DEFAULT_DATE.to_string();
    let mut axis = DEFAULT_AXIS.to_string();
    let mut compact = false;
    let mut inclusive = false;
    let mut excludes = Excludes::default();
    let mut names: Vec<Vec<String>> = vec![Vec::new()];
    let mut raws: Vec<Raw> = Vec::new();
    let mut description = false;
    for line in lines {
        if description {
            description = !line.ends_with('}');
            continue;
        }
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        match word {
            "title" => title = label_lines(rest),
            "dateFormat" => format = rest.to_string(),
            "axisFormat" => axis = rest.to_string(),
            "section" => names.push(label_lines(rest)),
            "excludes" => excludes.read(rest, &format)?,
            "inclusiveEndDates" => inclusive = true,
            "displayMode" | "displayMode:" => compact = rest == "compact",
            "accDescr" if rest.starts_with('{') => description = !rest.ends_with('}'),
            _ if IGNORED.contains(&word)
                || word.starts_with("accTitle:")
                || word.starts_with("accDescr:") => {}
            _ => raws.push(task(line, names.len() - 1, &format, inclusive)?),
        }
    }
    let times = resolve(&raws, &excludes)?;
    let mut sections: Vec<Section> = names
        .into_iter()
        .map(|name| Section {
            name,
            tasks: Vec::new(),
            rows: 0,
        })
        .collect();
    for (raw, (start, end)) in raws.into_iter().zip(times) {
        sections[raw.section].tasks.push(Task {
            name: raw.name,
            start,
            end,
            tags: raw.tags,
            row: 0,
        });
    }
    // The tasks before the first section, when there are none, leave no empty band.
    if sections[0].tasks.is_empty() {
        sections.remove(0);
    }
    for section in &mut sections {
        section.rows = rows(&mut section.tasks, compact);
    }
    Some(Gantt {
        title,
        axis,
        sections,
    })
}

/// Gives each task its row: one per task, or in compact mode the first row free at its start.
/// Returns the rows taken.
fn rows(tasks: &mut [Task], compact: bool) -> usize {
    let mut ends: Vec<i64> = Vec::new();
    for (k, task) in tasks.iter_mut().enumerate() {
        task.row = if compact {
            match ends.iter().position(|&e| e <= task.start) {
                Some(r) => r,
                None => {
                    ends.push(i64::MIN);
                    ends.len() - 1
                }
            }
        } else {
            k
        };
        if compact {
            ends[task.row] = task.end;
        }
    }
    if compact { ends.len() } else { tasks.len() }
}

/// `Name :tags, id, start, end`: the tags first, then 1, 2 or 3 items.
fn task(line: &str, section: usize, format: &str, inclusive: bool) -> Option<Raw> {
    let (name, data) = line.split_once(':')?;
    let name = label_lines(name);
    if name.is_empty() {
        return None;
    }
    let mut items: Vec<&str> = data.split(',').map(str::trim).collect();
    let mut tags = Tags::default();
    while let Some(&first) = items.first() {
        match first {
            "done" => tags.done = true,
            "active" => tags.active = true,
            "crit" => tags.crit = true,
            "milestone" => tags.milestone = true,
            _ => break,
        }
        items.remove(0);
    }
    let (id, start, end) = match items[..] {
        [end] => (None, Start::Previous, end),
        [start, end] => (None, start_of(start, format)?, end),
        [id, start, end] => (Some(id.to_string()), start_of(start, format)?, end),
        _ => return None,
    };
    Some(Raw {
        name,
        section,
        id,
        tags,
        start,
        end: end_of(end, format, inclusive)?,
    })
}

fn start_of(item: &str, format: &str) -> Option<Start> {
    match item.strip_prefix("after ") {
        Some(ids) => Some(Start::After(words(ids))),
        None => date(item, format).map(Start::At),
    }
}

/// An end: `until ids`, a date, or a length. With `inclusive`, an end date counts its whole day.
fn end_of(item: &str, format: &str, inclusive: bool) -> Option<End> {
    if let Some(ids) = item.strip_prefix("until ") {
        return Some(End::Until(words(ids)));
    }
    if let Some(at) = date(item, format) {
        return Some(End::At(if inclusive { at + DAY } else { at }));
    }
    length(item).map(End::Lasts)
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

/// The start and the end of each task, in the order of `raws`. `None` when a task refers to a
/// task that does not exist, or when tasks wait on each other.
fn resolve(raws: &[Raw], excludes: &Excludes) -> Option<Vec<(i64, i64)>> {
    if raws.is_empty() {
        return None;
    }
    let ids: HashMap<&str, usize> = raws
        .iter()
        .enumerate()
        .filter_map(|(k, r)| r.id.as_deref().map(|id| (id, k)))
        .collect();
    let mut times: Vec<Option<(i64, i64)>> = vec![None; raws.len()];
    let mut starts: Vec<Option<i64>> = vec![None; raws.len()];
    loop {
        let mut progress = false;
        for (k, raw) in raws.iter().enumerate() {
            if times[k].is_some() {
                continue;
            }
            if starts[k].is_none() {
                starts[k] = match &raw.start {
                    Start::At(at) => Some(*at),
                    Start::Previous => times.get(k.checked_sub(1)?).copied().flatten().map(|t| t.1),
                    Start::After(list) => latest(list, &ids, |i| times[i].map(|t| t.1))?,
                };
                progress |= starts[k].is_some();
            }
            let Some(start) = starts[k] else {
                continue;
            };
            let end = match &raw.end {
                End::At(at) => Some(*at),
                End::Until(list) => earliest(list, &ids, |i| starts[i])?,
                End::Lasts(length) => Some(stretch(start, add(start, *length)?, excludes)),
            };
            if let Some(end) = end {
                times[k] = Some((start, end.max(start)));
                progress = true;
            }
        }
        if !progress {
            break;
        }
    }
    times.into_iter().collect()
}

/// The latest of the times that `of` gives the tasks `list`. `None` for an unknown task, `Some(None)`
/// while one has no time yet.
fn latest(
    list: &[String],
    ids: &HashMap<&str, usize>,
    of: impl Fn(usize) -> Option<i64>,
) -> Option<Option<i64>> {
    let mut best: Option<i64> = None;
    for id in list {
        match of(*ids.get(id.as_str())?) {
            Some(t) => best = Some(best.map_or(t, |b| b.max(t))),
            None => return Some(None),
        }
    }
    Some(best)
}

/// The earliest of the times that `of` gives the tasks `list`, as `latest` gives the latest.
fn earliest(
    list: &[String],
    ids: &HashMap<&str, usize>,
    of: impl Fn(usize) -> Option<i64>,
) -> Option<Option<i64>> {
    let mut best: Option<i64> = None;
    for id in list {
        match of(*ids.get(id.as_str())?) {
            Some(t) => best = Some(best.map_or(t, |b| b.min(t))),
            None => return Some(None),
        }
    }
    Some(best)
}

/// The end of a task from `start` to `end`, pushed one day later for each day left out on the way.
fn stretch(start: i64, mut end: i64, excludes: &Excludes) -> i64 {
    if excludes.is_empty() {
        return end;
    }
    let mut day = start;
    while day <= end {
        if excludes.excluded(day.div_euclid(DAY)) {
            end += DAY;
        }
        day += DAY;
    }
    end
}

/// A length such as `90ms`, `1.5h`, `10m`, `3d`, `2w`, `1M` or `1y`.
fn length(item: &str) -> Option<Length> {
    let at = item.find(|c: char| !(c.is_ascii_digit() || c == '.'))?;
    let (number, unit) = item.split_at(at);
    let value: f64 = number.parse().ok()?;
    let unit_ms = match unit {
        "ms" => 1,
        "s" => SECOND,
        "m" => MINUTE,
        "h" => HOUR,
        "d" => DAY,
        "w" => WEEK,
        "M" | "y" if value.fract() == 0.0 => {
            let months = value as i64 * if unit == "y" { 12 } else { 1 };
            return Some(Length::Months(months));
        }
        _ => return None,
    };
    Some(Length::Millis((value * unit_ms as f64).round() as i64))
}

/// `at` moved by `length`. A month added to the 31st lands on the last day of a shorter month.
fn add(at: i64, length: Length) -> Option<i64> {
    match length {
        Length::Millis(ms) => at.checked_add(ms),
        Length::Months(months) => {
            let (day, time) = (at.div_euclid(DAY), at.rem_euclid(DAY));
            let (y, m, d) = civil(day);
            let index = y * 12 + i64::from(m) - 1 + months;
            let (y, m) = (index.div_euclid(12), (index.rem_euclid(12) + 1) as u32);
            let d = d.min(month_days(y, m));
            Some(days(y, m, d) * DAY + time)
        }
    }
}

/// The days from 1970-01-01 to the date `y`-`m`-`d` of the proleptic Gregorian calendar.
pub(super) fn days(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The year, the month and the day of the date `z` days after 1970-01-01.
pub(super) fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn month_days(y: i64, m: u32) -> u32 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The day of the week of the day `z` after 1970-01-01, 0 for a Sunday.
pub(super) fn weekday(z: i64) -> usize {
    (z + 4).rem_euclid(7) as usize
}

const DAY_NAMES: [&str; 7] = [
    "sunday",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
];

const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Formats that a date is read in when it does not follow the `dateFormat`.
const ISO: [&str; 5] = [
    "YYYY-MM-DDTHH:mm:ss",
    "YYYY-MM-DDTHH:mm",
    "YYYY-MM-DD HH:mm:ss",
    "YYYY-MM-DD HH:mm",
    "YYYY-MM-DD",
];

/// `text` read with the `dateFormat` `format`, or as an ISO date.
fn date(text: &str, format: &str) -> Option<i64> {
    read_date(text, format).or_else(|| ISO.iter().find_map(|f| read_date(text, f)))
}

/// The tokens of a `dateFormat`, longest first where one starts another.
const TOKENS: [&str; 18] = [
    "YYYY", "SSS", "YY", "MM", "DD", "HH", "hh", "mm", "ss", "SS", "M", "D", "H", "h", "m", "s",
    "S", "X",
];

/// `text` read with the `dateFormat` `format`: the tokens of `TOKENS`, `x`, `A` and `a`, text
/// between brackets and any other character as itself.
/// A part that the format leaves out is that of 1970-01-01 at 00:00.
fn read_date(text: &str, format: &str) -> Option<i64> {
    let (mut y, mut mo, mut d) = (1970_i64, 1_u32, 1_u32);
    let (mut h, mut mi, mut s, mut ms) = (0_u32, 0_u32, 0_u32, 0_u32);
    let mut pm: Option<bool> = None;
    let mut unix: Option<i64> = None;
    let mut rest = text.trim();
    let mut f = format.trim();
    while !f.is_empty() {
        if let Some(inner) = f.strip_prefix('[') {
            let (literal, after) = inner.split_once(']')?;
            rest = rest.strip_prefix(literal)?;
            f = after;
            continue;
        }
        if let Some(after) = f.strip_prefix('x') {
            let (n, r) = digits(rest, 15, true)?;
            unix = Some(n);
            (rest, f) = (r, after);
            continue;
        }
        if f.starts_with('A') || f.starts_with('a') {
            let head = rest.get(..2)?;
            pm = Some(match head.to_ascii_lowercase().as_str() {
                "am" => false,
                "pm" => true,
                _ => return None,
            });
            (rest, f) = (&rest[2..], &f[1..]);
            continue;
        }
        if let Some(token) = TOKENS.iter().find(|t| f.starts_with(**t)) {
            let max = match *token {
                "YYYY" => 4,
                "SSS" => 3,
                "S" => 1,
                "X" => 12,
                _ => 2,
            };
            let (n, r) = digits(rest, max, *token == "X")?;
            let small = u32::try_from(n).ok();
            match *token {
                "YYYY" => y = n,
                "YY" => y = 2000 + n,
                "MM" | "M" => mo = small?,
                "DD" | "D" => d = small?,
                "HH" | "H" | "hh" | "h" => h = small?,
                "mm" | "m" => mi = small?,
                "ss" | "s" => s = small?,
                "SSS" => ms = small?,
                "SS" => ms = small? * 10,
                "S" => ms = small? * 100,
                _ => unix = Some(n * SECOND),
            }
            (rest, f) = (r, &f[token.len()..]);
            continue;
        }
        let c = f.chars().next()?;
        rest = rest.strip_prefix(c)?;
        f = &f[c.len_utf8()..];
    }
    if !rest.is_empty() {
        return None;
    }
    if let Some(at) = unix {
        return Some(at);
    }
    match pm {
        Some(_) if !(1..=12).contains(&h) => return None,
        Some(true) if h < 12 => h += 12,
        Some(false) if h == 12 => h = 0,
        _ => {}
    }
    let valid = (1..=12).contains(&mo)
        && (1..=month_days(y, mo)).contains(&d)
        && h < 24
        && mi < 60
        && s < 60;
    valid.then(|| {
        days(y, mo, d) * DAY
            + i64::from(h) * HOUR
            + i64::from(mi) * MINUTE
            + i64::from(s) * SECOND
            + i64::from(ms)
    })
}

/// The number written by 1 to `max` digits at the start of `text`, after a minus sign when
/// `signed`, and the text after it.
fn digits(text: &str, max: usize, signed: bool) -> Option<(i64, &str)> {
    let (negative, body) = match text.strip_prefix('-') {
        Some(b) if signed => (true, b),
        _ => (false, text),
    };
    let len = body
        .bytes()
        .take(max)
        .take_while(u8::is_ascii_digit)
        .count();
    if len == 0 {
        return None;
    }
    let n: i64 = body[..len].parse().ok()?;
    Some((if negative { -n } else { n }, &body[len..]))
}

/// `at` written with the `strftime` pattern `pattern`: `%Y`, `%y`, `%m`, `%d`, `%e`, `%H`, `%I`,
/// `%M`, `%S`, `%L`, `%p`, `%a`, `%A`, `%b`, `%B`, `%j` and `%%`. Another directive stays as written.
pub(super) fn strftime(at: i64, pattern: &str) -> String {
    let day = at.div_euclid(DAY);
    let time = at.rem_euclid(DAY);
    let (y, m, d) = civil(day);
    let (h, mi, s, ms) = (
        time / HOUR,
        time % HOUR / MINUTE,
        time % MINUTE / SECOND,
        time % SECOND,
    );
    let mut out = String::new();
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let Some(k) = chars.next() else {
            out.push('%');
            break;
        };
        let month = MONTH_NAMES[(m - 1) as usize];
        let weekday = DAY_NAMES[weekday(day)];
        match k {
            'Y' => out.push_str(&y.to_string()),
            'y' => out.push_str(&format!("{:02}", y.rem_euclid(100))),
            'm' => out.push_str(&format!("{m:02}")),
            'd' => out.push_str(&format!("{d:02}")),
            'e' => out.push_str(&format!("{d:>2}")),
            'H' => out.push_str(&format!("{h:02}")),
            'I' => out.push_str(&format!("{:02}", (h + 11) % 12 + 1)),
            'M' => out.push_str(&format!("{mi:02}")),
            'S' => out.push_str(&format!("{s:02}")),
            'L' => out.push_str(&format!("{ms:03}")),
            'p' => out.push_str(if h < 12 { "AM" } else { "PM" }),
            'b' => out.push_str(&month[..3]),
            'B' => out.push_str(month),
            'a' => out.push_str(&capital(&weekday[..3])),
            'A' => out.push_str(&capital(weekday)),
            'j' => out.push_str(&format!("{:03}", day - days(y, 1, 1) + 1)),
            '%' => out.push('%'),
            other => {
                out.push('%');
                out.push(other);
            }
        }
    }
    out
}

fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Steps between 2 ticks of the time axis, in milliseconds, the shortest first.
const STEPS: [i64; 21] = [
    SECOND,
    2 * SECOND,
    5 * SECOND,
    10 * SECOND,
    15 * SECOND,
    30 * SECOND,
    MINUTE,
    2 * MINUTE,
    5 * MINUTE,
    10 * MINUTE,
    15 * MINUTE,
    30 * MINUTE,
    HOUR,
    2 * HOUR,
    3 * HOUR,
    6 * HOUR,
    12 * HOUR,
    DAY,
    2 * DAY,
    WEEK,
    2 * WEEK,
];

/// Steps between 2 ticks past the fixed ones, in calendar months.
const MONTH_STEPS: [i64; 6] = [1, 2, 3, 6, 12, 60];

/// The times of the ticks within `lo..=hi` taken every `step`. A tick of a fixed step falls on a
/// multiple of it, a week on a Monday. A tick of `months` falls on the first of a month.
fn ticks_of(lo: i64, hi: i64, step: Result<i64, i64>) -> Vec<i64> {
    match step {
        Ok(step) => {
            // 1970-01-05 is a Monday.
            let origin = if step % WEEK == 0 { 4 * DAY } else { 0 };
            let first = (lo - origin).div_euclid(step) * step + origin;
            let first = if first < lo { first + step } else { first };
            (0..)
                .map(|k| first + k * step)
                .take_while(|&t| t <= hi)
                .collect()
        }
        Err(months) => {
            let (y, m, _) = civil(lo.div_euclid(DAY));
            let mut index = y * 12 + i64::from(m) - 1;
            index = index.div_euclid(months) * months;
            let mut out = Vec::new();
            loop {
                let at = days(index.div_euclid(12), (index.rem_euclid(12) + 1) as u32, 1) * DAY;
                if at > hi {
                    break;
                }
                if at >= lo {
                    out.push(at);
                }
                index += months;
            }
            out
        }
    }
}

/// The ticks of the axis from `lo` to `hi`, with their labels: the shortest step whose labels,
/// measured by `width`, differ and keep `room` apart when the span takes `length`.
/// At least the first and the last time when no step fits.
pub(super) fn ticks(
    lo: i64,
    hi: i64,
    pattern: &str,
    length: f64,
    room: f64,
    width: impl Fn(&str) -> f64,
) -> Vec<(i64, String)> {
    let span = (hi - lo) as f64;
    let steps = STEPS
        .iter()
        .map(|&s| Ok(s))
        .chain(MONTH_STEPS.iter().map(|&m| Err(m)));
    for step in steps {
        let times = ticks_of(lo, hi, step);
        if times.len() > 1 + (length / room) as usize {
            continue;
        }
        let labels: Vec<(i64, String)> = times.iter().map(|&t| (t, strftime(t, pattern))).collect();
        let widest = labels.iter().map(|l| width(&l.1)).fold(0.0, f64::max);
        let gap = |a: i64, b: i64| (b - a) as f64 / span * length;
        // Labels that the pattern writes alike would not tell their ticks apart.
        let apart = labels
            .windows(2)
            .all(|w| gap(w[0].0, w[1].0) >= widest + room && w[0].1 != w[1].1);
        if apart && !labels.is_empty() {
            return labels;
        }
    }
    vec![(lo, strftime(lo, pattern)), (hi, strftime(hi, pattern))]
}

/// Blank cells between the names and the bars.
const COLUMN_GAP: usize = 2;
/// Cells of the bars under which the chart is not worth drawing.
const MIN_BARS: usize = 16;
/// Blank cells kept between 2 labels of the axis.
const TICK_ROOM: usize = 2;

/// The colour of a task of `role` in the diagram palette of the theme.
fn task_tint(role: Role) -> u8 {
    match role {
        Role::Task => tint::STEP,
        Role::Done => tint::GROUP,
        Role::Active => tint::STORE,
        Role::Crit => tint::MAIN,
        Role::Milestone => tint::DECISION,
    }
}

/// Draws `gantt` within `width` columns: the title, each section name over its tasks, a bar
/// per task on the columns of its time, and the axis under them. `None` when it does not fit.
fn draw(gantt: &Gantt, width: usize, opts: &RenderOptions) -> Option<Vec<Line>> {
    let indent = usize::from(gantt.sections.iter().any(|s| !s.name.is_empty())) * 2;
    let names = gantt
        .sections
        .iter()
        .flat_map(|s| &s.tasks)
        .map(|t| display_width(&t.name.join(" ")) + indent)
        .max()
        .unwrap_or(0);
    let left = names + COLUMN_GAP;
    let cells = width.checked_sub(left)?;
    if cells < MIN_BARS {
        return None;
    }
    let (lo, hi) = gantt.span();
    let scale = cells as f64 / (hi - lo) as f64;
    let column = |t: i64| ((t - lo) as f64 * scale).round() as usize;
    let mut out: Vec<Line> = Vec::new();
    let strong = opts.theme.base.bold();
    for line in &gantt.title {
        if display_width(line) > width {
            return None;
        }
        out.push(vec![Segment::new(line.clone(), strong)]);
    }
    for section in &gantt.sections {
        let name = section.name.join(" ");
        if display_width(&name) > width {
            return None;
        }
        if !name.is_empty() {
            out.push(vec![Segment::new(name, strong)]);
        }
        // Each row holds the names and the bars of its tasks, in the order of their starts.
        for row in 0..section.rows {
            let mut tasks: Vec<&Task> = section.tasks.iter().filter(|t| t.row == row).collect();
            tasks.sort_by_key(|t| t.start);
            let label = tasks
                .iter()
                .map(|t| t.name.join(" "))
                .collect::<Vec<_>>()
                .join(", ");
            let label = if display_width(&label) + indent > names {
                tasks[0].name.join(" ")
            } else {
                label
            };
            let pad = " ".repeat(left - indent - display_width(&label));
            let mut line = vec![Segment::new(
                format!("{}{label}{pad}", " ".repeat(indent)),
                opts.theme.base,
            )];
            let mut at = 0;
            for task in tasks {
                let (a, b) = (column(task.start).max(at), column(task.end));
                let style = opts.theme.diagram[usize::from(task_tint(task.tags.role()))];
                let glyphs: String = if task.tags.milestone {
                    let mid = column(task.start + (task.end - task.start) / 2).max(at);
                    line.push(Segment::new(" ".repeat(mid - at), opts.theme.base));
                    at = mid + 1;
                    opts.glyphs.composition.to_string()
                } else {
                    line.push(Segment::new(" ".repeat(a - at), opts.theme.base));
                    let n = b.saturating_sub(a).max(1);
                    at = a + n;
                    std::iter::repeat_n(opts.glyphs.bar, n).collect()
                };
                line.push(Segment::new(glyphs, style));
            }
            out.push(line);
        }
    }
    // The axis: a rule with a mark at each tick, and the labels that fit under it.
    let ticks = ticks(lo, hi, &gantt.axis, cells as f64, TICK_ROOM as f64, |s| {
        display_width(s) as f64
    });
    let b = &opts.glyphs.borders;
    let mut rule: Vec<char> = vec![b.h; cells];
    let mut labels = String::new();
    for (t, label) in &ticks {
        let c = column(*t).min(cells - 1);
        rule[c] = b.top_mid;
        let w = display_width(label);
        let x = c.min(cells.saturating_sub(w));
        let used = display_width(&labels);
        if x >= used + usize::from(used > 0) * TICK_ROOM {
            labels.push_str(&" ".repeat(x - used));
            labels.push_str(label);
        }
    }
    out.push(vec![
        Segment::new(" ".repeat(left), opts.theme.base),
        Segment::new(
            rule.into_iter().collect::<String>(),
            opts.theme.table_border,
        ),
    ]);
    out.push(vec![Segment::new(
        format!("{}{labels}", " ".repeat(left)),
        opts.theme.base,
    )]);
    Some(out)
}

/// Draws a `gantt` block within `width` columns.
pub fn render(code: &str, width: usize, opts: &RenderOptions) -> Option<Vec<Line>> {
    draw(&parse(code)?, width, opts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(src: &str, width: usize) -> Option<String> {
        let lines = render(src, width, &RenderOptions::plain(width))?;
        Some(
            lines
                .iter()
                .map(|l| l.iter().map(|s| s.text.as_str()).collect::<String>() + "\n")
                .collect(),
        )
    }

    #[test]
    fn reads_the_date_formats() {
        assert_eq!(
            date("2024-03-01", "YYYY-MM-DD"),
            Some(days(2024, 3, 1) * DAY)
        );
        assert_eq!(
            date("01:02:03", "HH:mm:ss"),
            Some(HOUR + 2 * MINUTE + 3 * SECOND)
        );
        assert_eq!(date("12:30", "HH:mm"), Some(12 * HOUR + 30 * MINUTE));
        assert_eq!(
            date("05/02/2024 7pm", "DD/MM/YYYY ha"),
            Some(days(2024, 2, 5) * DAY + 19 * HOUR)
        );
        assert_eq!(date("2024-02-30", "YYYY-MM-DD"), None);
        assert_eq!(date("25:00", "HH:mm"), None);
        // An ISO date reads whatever the format.
        assert_eq!(date("2024-03-01", "HH:mm"), Some(days(2024, 3, 1) * DAY));
        assert_eq!(date("1700000000", "X"), Some(1_700_000_000 * SECOND));
    }

    #[test]
    fn reads_the_lengths() {
        assert_eq!(length("250ms"), Some(Length::Millis(250)));
        assert_eq!(length("1.5h"), Some(Length::Millis(90 * MINUTE)));
        assert_eq!(length("10m"), Some(Length::Millis(10 * MINUTE)));
        assert_eq!(length("3d"), Some(Length::Millis(3 * DAY)));
        assert_eq!(length("2w"), Some(Length::Millis(2 * WEEK)));
        assert_eq!(length("1M"), Some(Length::Months(1)));
        assert_eq!(length("1y"), Some(Length::Months(12)));
        assert_eq!(length("1.5M"), None);
        assert_eq!(length("3x"), None);
        let jan31 = days(2023, 1, 31) * DAY;
        assert_eq!(add(jan31, Length::Months(1)), Some(days(2023, 2, 28) * DAY));
    }

    #[test]
    fn the_calendar_round_trips() {
        for z in [-800_000, -1, 0, 59, 11_016, 19_782, 2_932_896] {
            let (y, m, d) = civil(z);
            assert_eq!(days(y, m, d), z, "{y}-{m}-{d}");
        }
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(weekday(0), 4);
        assert_eq!(weekday(days(2024, 6, 3)), 1);
    }

    #[test]
    fn writes_the_axis_formats() {
        let at = days(2024, 3, 9) * DAY + 14 * HOUR + 5 * MINUTE + 7 * SECOND;
        assert_eq!(strftime(at, "%H:%M"), "14:05");
        assert_eq!(strftime(at, "%d/%m"), "09/03");
        assert_eq!(strftime(at, "%Y-%m-%d"), "2024-03-09");
        assert_eq!(strftime(at, "%b %d"), "Mar 09");
        assert_eq!(
            strftime(at, "%a %e %B, %I %p %S %q %%"),
            "Sat  9 March, 02 PM 07 %q %"
        );
    }

    #[test]
    fn starts_after_ends_until_and_follows_the_previous_task() {
        let g = parse(
            "gantt\n dateFormat YYYY-MM-DD\n section A\n First :a1, 2024-01-01, 3d\n \
             Then :after a1, 2d\n Next :2d\n Last :b1, after a1 c1, until z1\n \
             Other :c1, 2024-01-02, 2024-01-08\n Stop :milestone, z1, 2024-01-10, 0d\n",
        )
        .unwrap();
        let t = &g.sections[0].tasks;
        let day = |d: u32| days(2024, 1, d) * DAY;
        assert_eq!((t[1].start, t[1].end), (day(4), day(6)));
        assert_eq!((t[2].start, t[2].end), (day(6), day(8)));
        assert_eq!((t[3].start, t[3].end), (day(8), day(10)));
        assert_eq!((t[4].start, t[4].end), (day(2), day(8)));
        assert!(t[5].tags.milestone && t[5].start == t[5].end);
    }

    #[test]
    fn excluded_days_push_the_end() {
        // 2024-06-07 is a Friday: 3 days end on the Wednesday after the weekend.
        let g = parse(
            "gantt\n dateFormat YYYY-MM-DD\n excludes weekends\n A :2024-06-07, 3d\n \
             B :2024-06-07, 2024-06-10\n",
        )
        .unwrap();
        let t = &g.sections[0].tasks;
        assert_eq!(t[0].end, days(2024, 6, 12) * DAY);
        assert_eq!(t[1].end, days(2024, 6, 10) * DAY);
    }

    #[test]
    fn compact_mode_shares_rows() {
        let g = parse(
            "gantt\n dateFormat HH:mm\n displayMode compact\n section S\n KO :00:00, 10m\n \
             OK :00:10, 10m\n Long :00:05, 30m\n",
        )
        .unwrap();
        let rows: Vec<usize> = g.sections[0].tasks.iter().map(|t| t.row).collect();
        assert_eq!(rows, [0, 0, 1]);
        assert_eq!(g.sections[0].rows, 2);
    }

    #[test]
    fn ignores_what_changes_nothing_and_refuses_what_does_not_read() {
        let src = "gantt\n todayMarker off\n tickInterval 1day\n weekday monday\n \
                   accTitle: x\n accDescr {\n many\n lines\n }\n inclusiveEndDates\n \
                   A :2024-01-01, 2024-01-02\n";
        let g = parse(src).unwrap();
        assert_eq!(g.sections[0].tasks[0].end, days(2024, 1, 3) * DAY);
        assert!(parse("gantt\n title Only a title\n").is_none());
        assert!(parse("gantt\n A :yesterday, 1d\n").is_none());
        assert!(parse("gantt\n A :after nobody, 1d\n").is_none());
        assert!(parse("gantt\n A :1d\n").is_none());
        assert!(parse("gantt\n this is not a task\n").is_none());
        assert!(parse("gantt\n A :2024-01-01, 3 days\n").is_none());
        assert!(parse("graph TD\n A --> B\n").is_none());
    }

    #[test]
    fn ticks_keep_their_labels_apart() {
        let found = ticks(0, 90 * MINUTE, "%H:%M", 60.0, 2.0, |s| s.len() as f64);
        let times: Vec<i64> = found.iter().map(|t| t.0).collect();
        let quarters: Vec<i64> = (0..7).map(|k| k * 15 * MINUTE).collect();
        assert_eq!(times, quarters);
        assert_eq!(found[2].1, "00:30");
        let months = ticks(
            days(2024, 1, 15) * DAY,
            days(2024, 5, 2) * DAY,
            "%b",
            400.0,
            10.0,
            |s| s.len() as f64,
        );
        assert_eq!(months[0].1, "Feb");
        assert_eq!(months.len(), 4);
    }

    #[test]
    fn a_milestone_is_one_glyph() {
        let art = plain(
            "gantt\n dateFormat HH:mm\n A :00:00, 1h\n M :milestone, 00:30, 0m\n",
            40,
        )
        .unwrap();
        assert_eq!(art.lines().nth(1).unwrap().matches('*').count(), 1, "{art}");
    }
}
