//! What a push changes in a space: the plan from the pages of a site and the pages of the space, and its application.

use std::collections::{BTreeMap, HashMap};
use std::fs;

use anyhow::{Result, anyhow, bail};

use super::api::{Confluence, Owner, Remote};
use super::export::{Page, Tree};
use super::settings::Kind;

/// What to do with the pages that the site no longer holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum Orphans {
    /// List them and leave them in place.
    #[default]
    Report,
    /// Archive them. Confluence Cloud only.
    Archive,
    /// Move them to the trash.
    Delete,
}

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Overwrite a page that a person edited.
    pub overwrite: bool,
    /// Take the pages of the space that have the title of a page of the site.
    pub adopt: bool,
    /// Take this page of the space for this page of the site, as `ID=PAGE`.
    pub adopt_ids: Vec<(String, String)>,
    pub orphans: Orphans,
    /// The pages to write, by path or `section:NAME`. All of them when empty.
    pub only: Vec<String>,
}

/// What a push does to a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Create,
    /// Take a page of the space as the page of the site.
    Adopt(String),
    Update {
        title: bool,
        body: bool,
        parent: bool,
    },
    /// Write the page again after a push that did not end.
    Redo,
    Unchanged,
}

#[derive(Debug, Clone)]
pub struct Step {
    /// The index of the page in the tree.
    pub page: usize,
    pub change: Change,
    pub remote: Option<Remote>,
    /// Why the page cannot be written.
    pub conflict: Option<String>,
    /// The attachments to send.
    pub attachments: Vec<String>,
    /// The labels to add.
    pub add_labels: Vec<String>,
    /// The labels that dkt added before and that the site no longer asks for.
    pub remove_labels: Vec<String>,
}

impl Step {
    fn labels_change(&self) -> bool {
        !self.add_labels.is_empty() || !self.remove_labels.is_empty()
    }
}

/// The labels of `page` that `remote` lacks.
fn missing_labels(page: &Page, remote: Option<&Remote>) -> Vec<String> {
    page.labels
        .iter()
        .filter(|l| remote.is_none_or(|r| !r.labels.contains(l)))
        .cloned()
        .collect()
}

#[derive(Debug)]
pub struct Plan {
    pub steps: Vec<Step>,
    pub orphans: Vec<Remote>,
}

impl Plan {
    pub fn conflicts(&self) -> usize {
        self.steps.iter().filter(|s| s.conflict.is_some()).count()
    }
}

/// The ids of the pages that `only` selects, and the pages above them.
fn selected(tree: &Tree, only: &[String]) -> Result<Option<Vec<String>>> {
    if only.is_empty() {
        return Ok(None);
    }
    let mut out: Vec<String> = Vec::new();
    for name in only {
        let id = tree
            .pages
            .iter()
            .map(|p| p.id.as_str())
            .find(|id| id == name || id.strip_prefix("page:") == Some(name))
            .ok_or_else(|| anyhow!("the site has no page '{name}'"))?;
        let mut at = Some(id.to_string());
        while let Some(current) = at {
            at = tree
                .pages
                .iter()
                .find(|p| p.id == current)
                .and_then(|p| p.parent.clone());
            if !out.contains(&current) {
                out.push(current);
            }
        }
    }
    Ok(Some(out))
}

/// The plan of a push, from the pages of the site and those of the space.
/// `me` is the account that pushes.
pub fn plan(
    tree: &Tree,
    remotes: &[Remote],
    me: &str,
    root: Option<&str>,
    opts: &Options,
) -> Result<Plan> {
    let only = selected(tree, &opts.only)?;
    let owned: HashMap<&str, &Remote> = remotes
        .iter()
        .filter_map(|r| {
            let owner = r.owner.as_ref().filter(|o| o.site == tree.site)?;
            Some((owner.id.as_str(), r))
        })
        .collect();
    let by_title: HashMap<&str, &Remote> = remotes.iter().map(|r| (r.title.as_str(), r)).collect();
    let by_id: HashMap<&str, &Remote> = remotes.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut steps = Vec::new();
    for (index, page) in tree.pages.iter().enumerate() {
        if only.as_ref().is_some_and(|o| !o.contains(&page.id)) {
            continue;
        }
        let expected_parent: Option<String> = match &page.parent {
            Some(parent) => owned.get(parent.as_str()).map(|r| r.id.clone()),
            None => root.map(str::to_string),
        };
        let parent_known = page.parent.is_none() || expected_parent.is_some();
        let adopted = opts
            .adopt_ids
            .iter()
            .find(|(_, local)| *local == page.id || format!("page:{local}") == page.id)
            .and_then(|(id, _)| by_id.get(id.as_str()).copied());
        let step = match owned.get(page.id.as_str()) {
            Some(remote) => owned_step(
                index,
                page,
                remote,
                expected_parent.as_deref(),
                parent_known,
                opts,
            ),
            None => {
                let same_title = by_title.get(page.title.as_str()).copied();
                let mut step = Step {
                    page: index,
                    change: Change::Create,
                    remote: None,
                    conflict: None,
                    attachments: page.attachments.iter().map(|a| a.name.clone()).collect(),
                    add_labels: page.labels.clone(),
                    remove_labels: Vec::new(),
                };
                if let Some(remote) = adopted {
                    step.change = Change::Adopt(remote.id.clone());
                    step.add_labels = missing_labels(page, Some(remote));
                    step.remote = Some(remote.clone());
                } else if let Some(remote) = same_title {
                    let mine = remote.owner.as_ref().is_some_and(|o| o.site == tree.site);
                    let recovered = remote.owner.is_none()
                        && remote.version == 1
                        && remote.created_by.as_deref() == Some(me)
                        && remote.parent == expected_parent;
                    if recovered || (opts.adopt && !mine) {
                        step.change = Change::Adopt(remote.id.clone());
                        step.add_labels = missing_labels(page, Some(remote));
                        step.remote = Some(remote.clone());
                    } else {
                        step.conflict = Some(if mine {
                            "another page of the site has this title in the space".into()
                        } else {
                            "a page of the space has this title and dkt did not write it".into()
                        });
                    }
                }
                step
            }
        };
        steps.push(step);
    }
    let orphans = if only.is_some() {
        Vec::new()
    } else {
        remotes
            .iter()
            .filter(|r| {
                r.owner.as_ref().is_some_and(|o| {
                    o.site == tree.site && !tree.pages.iter().any(|p| p.id == o.id)
                })
            })
            .cloned()
            .collect()
    };
    Ok(Plan { steps, orphans })
}

fn owned_step(
    index: usize,
    page: &Page,
    remote: &Remote,
    expected_parent: Option<&str>,
    parent_known: bool,
    opts: &Options,
) -> Step {
    let owner = remote.owner.as_ref().expect("an owned page has an owner");
    let attachments: Vec<String> = page
        .attachments
        .iter()
        .filter(|a| owner.attachments.get(&a.name) != Some(&a.hash))
        .map(|a| a.name.clone())
        .collect();
    let mut step = Step {
        page: index,
        change: Change::Unchanged,
        remote: Some(remote.clone()),
        conflict: None,
        attachments,
        add_labels: missing_labels(page, Some(remote)),
        remove_labels: owner
            .labels
            .iter()
            .filter(|l| !page.labels.contains(l) && remote.labels.contains(l))
            .cloned()
            .collect(),
    };
    if remote.version > owner.version && !opts.overwrite {
        step.conflict = Some("a person edited the page since the last push".into());
        return step;
    }
    if remote.version < owner.version {
        step.change = Change::Redo;
        return step;
    }
    let title = remote.title != page.title;
    let body = owner.hash != page.content || remote.version > owner.version;
    let parent = !parent_known || remote.parent.as_deref() != expected_parent;
    if title || body || parent {
        step.change = Change::Update {
            title,
            body,
            parent,
        };
    }
    step
}

/// What a push did.
#[derive(Debug, Default)]
pub struct Outcome {
    pub created: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub skipped: Vec<String>,
    pub orphans: usize,
}

/// The property of a page after a push of `step`.
/// The labels it holds are those that dkt added and that the page still asks for.
fn owner_of(
    tree: &Tree,
    page: &Page,
    step: &Step,
    version: u64,
    previous: Option<&Remote>,
) -> Owner {
    let mut attachments: BTreeMap<String, String> = previous
        .and_then(|r| r.owner.as_ref())
        .map(|o| o.attachments.clone())
        .unwrap_or_default();
    for a in &page.attachments {
        attachments.insert(a.name.clone(), a.hash.clone());
    }
    let mut labels: Vec<String> = previous
        .and_then(|r| r.owner.as_ref())
        .map(|o| o.labels.clone())
        .unwrap_or_default();
    labels.retain(|l| page.labels.contains(l));
    for label in &step.add_labels {
        if !labels.contains(label) {
            labels.push(label.clone());
        }
    }
    labels.sort();
    Owner {
        site: tree.site.clone(),
        id: page.id.clone(),
        hash: page.content.clone(),
        version,
        attachments,
        labels,
        property_version: previous
            .and_then(|r| r.owner.as_ref())
            .map_or(1, |o| o.property_version),
    }
}

fn send_attachments(api: &Confluence, page: &Page, id: &str, names: &[String]) -> Result<()> {
    for attachment in page.attachments.iter().filter(|a| names.contains(&a.name)) {
        let bytes = fs::read(&attachment.path)?;
        api.attach(id, &attachment.name, &bytes)?;
    }
    Ok(())
}

fn send_labels(api: &Confluence, id: &str, step: &Step) -> Result<()> {
    api.add_labels(id, &step.add_labels)?;
    for label in &step.remove_labels {
        api.remove_label(id, label)?;
    }
    Ok(())
}

/// Writes the plan to the space.
/// A page that conflicts is left as it is, and the pages that do not depend on it are written.
pub fn apply(
    api: &Confluence,
    tree: &Tree,
    plan: &Plan,
    opts: &Options,
    root: Option<&str>,
) -> Result<Outcome> {
    if opts.orphans == Orphans::Archive && api.settings.kind == Kind::Datacenter {
        bail!("Confluence Data Center cannot archive a page: use --orphans delete");
    }
    let mut outcome = Outcome::default();
    let mut ids: HashMap<String, String> = HashMap::new();
    for step in &plan.steps {
        let page = &tree.pages[step.page];
        if let Some(remote) = &step.remote {
            ids.insert(page.id.clone(), remote.id.clone());
        }
    }
    for step in &plan.steps {
        let page = &tree.pages[step.page];
        if let Some(reason) = &step.conflict {
            outcome.skipped.push(format!("{}: {reason}", page.id));
            continue;
        }
        let parent: Option<String> = match &page.parent {
            Some(parent) => match ids.get(parent) {
                Some(id) => Some(id.clone()),
                None => {
                    outcome
                        .skipped
                        .push(format!("{}: its parent was not written", page.id));
                    continue;
                }
            },
            None => root.map(str::to_string),
        };
        let result = write(api, tree, page, step, parent.as_deref(), &mut outcome);
        match result {
            Ok(id) => {
                ids.insert(page.id.clone(), id);
            }
            Err(error) => outcome.skipped.push(format!("{}: {error:#}", page.id)),
        }
    }
    order(api, tree, &ids, root)?;
    for orphan in &plan.orphans {
        match opts.orphans {
            Orphans::Report => {}
            Orphans::Archive => {
                api.archive(&orphan.id)?;
                outcome.orphans += 1;
            }
            Orphans::Delete => {
                api.trash(&orphan.id)?;
                outcome.orphans += 1;
            }
        }
    }
    Ok(outcome)
}

fn write(
    api: &Confluence,
    tree: &Tree,
    page: &Page,
    step: &Step,
    parent: Option<&str>,
    outcome: &mut Outcome,
) -> Result<String> {
    let all: Vec<String> = page.attachments.iter().map(|a| a.name.clone()).collect();
    match &step.change {
        Change::Create => {
            let created = api.create(&page.title, &page.body, parent)?;
            send_attachments(api, page, &created.id, &all)?;
            send_labels(api, &created.id, step)?;
            let owner = owner_of(tree, page, step, created.version, None);
            api.mark(&created.id, &owner, false)?;
            outcome.created += 1;
            Ok(created.id)
        }
        Change::Adopt(_) | Change::Update { .. } | Change::Redo => {
            let remote = step.remote.as_ref().expect("a written page has a remote");
            let version = remote.version + 1;
            let owner = owner_of(tree, page, step, version, Some(remote));
            api.mark(&remote.id, &owner, remote.owner.is_some())?;
            send_attachments(api, page, &remote.id, &step.attachments)?;
            send_labels(api, &remote.id, step)?;
            api.update(&remote.id, version, &page.title, &page.body, parent)?;
            outcome.updated += 1;
            Ok(remote.id.clone())
        }
        Change::Unchanged => {
            let remote = step
                .remote
                .as_ref()
                .expect("an unchanged page has a remote");
            if !step.attachments.is_empty() || step.labels_change() {
                send_attachments(api, page, &remote.id, &step.attachments)?;
                send_labels(api, &remote.id, step)?;
                let owner = owner_of(tree, page, step, remote.version, Some(remote));
                api.mark(&remote.id, &owner, true)?;
                outcome.updated += 1;
            } else {
                outcome.unchanged += 1;
            }
            Ok(remote.id.clone())
        }
    }
}

/// Puts the pages of the site in the order of their weights, under each page.
fn order(
    api: &Confluence,
    tree: &Tree,
    ids: &HashMap<String, String>,
    root: Option<&str>,
) -> Result<()> {
    let mut groups: BTreeMap<String, Vec<&Page>> = BTreeMap::new();
    for page in &tree.pages {
        if !ids.contains_key(&page.id) {
            continue;
        }
        let parent = match &page.parent {
            Some(parent) => match ids.get(parent) {
                Some(id) => id.clone(),
                None => continue,
            },
            None => match root {
                Some(root) => root.to_string(),
                None => continue,
            },
        };
        groups.entry(parent).or_default().push(page);
    }
    for (parent, mut pages) in groups {
        pages.sort_by(|a, b| (a.weight, &a.title).cmp(&(b.weight, &b.title)));
        let wanted: Vec<&String> = pages.iter().filter_map(|p| ids.get(&p.id)).collect();
        let mut current: Vec<String> = api
            .children(&parent)?
            .into_iter()
            .filter(|id| wanted.contains(&id))
            .collect();
        for k in 0..wanted.len() {
            let want = wanted[k];
            if current.get(k) == Some(want) {
                continue;
            }
            match k {
                0 => match current.first() {
                    Some(first) => api.place(want, "before", first)?,
                    None => continue,
                },
                _ => api.place(want, "after", wanted[k - 1])?,
            }
            current.retain(|id| id != want);
            current.insert(k.min(current.len()), want.clone());
        }
    }
    Ok(())
}

/// A line that says what the plan does to a page, with the labels it adds and removes.
pub fn describe(tree: &Tree, step: &Step) -> String {
    let page = &tree.pages[step.page];
    let mut what = match (&step.conflict, &step.change) {
        (Some(reason), _) => format!("conflict  {reason}"),
        (None, Change::Create) => "create".to_string(),
        (None, Change::Adopt(_)) => "adopt".to_string(),
        (None, Change::Redo) => "update    interrupted push".to_string(),
        (
            None,
            Change::Update {
                title,
                body,
                parent,
            },
        ) => {
            let mut parts = Vec::new();
            if *title {
                parts.push("title");
            }
            if *body {
                parts.push("body");
            }
            if *parent {
                parts.push("parent");
            }
            if step.labels_change() {
                parts.push("labels");
            }
            format!("update    {}", parts.join(", "))
        }
        (None, Change::Unchanged) => {
            let mut parts = Vec::new();
            if !step.attachments.is_empty() {
                parts.push("attachments");
            }
            if step.labels_change() {
                parts.push("labels");
            }
            if parts.is_empty() {
                "unchanged".to_string()
            } else {
                format!("update    {}", parts.join(", "))
            }
        }
    };
    if step.conflict.is_none() && step.labels_change() {
        let signed: Vec<String> = step
            .add_labels
            .iter()
            .map(|l| format!("+{l}"))
            .chain(step.remove_labels.iter().map(|l| format!("-{l}")))
            .collect();
        what.push_str(&format!(" [{}]", signed.join(" ")));
    }
    format!("{what}  {} ({})", page.title, page.id)
}

pub fn check_clean(outcome: &Outcome) -> Result<()> {
    if outcome.skipped.is_empty() {
        return Ok(());
    }
    bail!(
        "{} page(s) were not written:\n{}",
        outcome.skipped.len(),
        outcome.skipped.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(id: &str, title: &str, hash: &str) -> Page {
        Page {
            id: id.into(),
            title: title.into(),
            parent: None,
            weight: 0,
            body_file: String::new(),
            body: String::new(),
            hash: hash.into(),
            content: hash.into(),
            labels: Vec::new(),
            attachments: Vec::new(),
        }
    }

    fn tree(pages: Vec<Page>) -> Tree {
        Tree {
            site: "T".into(),
            pages,
            warnings: Vec::new(),
        }
    }

    fn remote(id: &str, title: &str, version: u64, owner: Option<(&str, u64)>) -> Remote {
        Remote {
            id: id.into(),
            title: title.into(),
            version,
            parent: None,
            created_by: Some("me".into()),
            owner: owner.map(|(page, pushed)| Owner {
                site: "T".into(),
                id: page.into(),
                hash: "h".into(),
                version: pushed,
                attachments: BTreeMap::new(),
                labels: Vec::new(),
                property_version: 1,
            }),
            labels: Vec::new(),
        }
    }

    fn change(tree: &Tree, remotes: &[Remote]) -> Step {
        let plan = plan(tree, remotes, "me", None, &Options::default()).unwrap();
        plan.steps.into_iter().next().unwrap()
    }

    #[test]
    fn a_page_in_sync_is_unchanged() {
        let t = tree(vec![page("page:a", "A", "h")]);
        let step = change(&t, &[remote("1", "A", 3, Some(("page:a", 3)))]);
        assert_eq!(step.change, Change::Unchanged);
    }

    #[test]
    fn a_push_that_did_not_end_is_written_again() {
        let t = tree(vec![page("page:a", "A", "h")]);
        let step = change(&t, &[remote("1", "A", 3, Some(("page:a", 4)))]);
        assert_eq!(step.change, Change::Redo);
    }

    #[test]
    fn a_newer_version_than_the_push_wrote_is_an_edit() {
        let t = tree(vec![page("page:a", "A", "h")]);
        let step = change(&t, &[remote("1", "A", 5, Some(("page:a", 3)))]);
        assert!(step.conflict.is_some());
    }

    #[test]
    fn a_page_the_push_made_and_never_marked_is_taken_back() {
        let t = tree(vec![page("page:a", "A", "h")]);
        let step = change(&t, &[remote("1", "A", 1, None)]);
        assert_eq!(step.change, Change::Adopt("1".into()));
        let step = change(&t, &[remote("1", "A", 2, None)]);
        assert!(step.conflict.is_some());
    }

    #[test]
    fn the_orphans_are_the_marked_pages_the_site_lacks() {
        let t = tree(vec![page("page:a", "A", "h")]);
        let remotes = [
            remote("1", "A", 1, Some(("page:a", 1))),
            remote("2", "Gone", 1, Some(("page:gone", 1))),
            remote("3", "Hand", 1, None),
        ];
        let plan = plan(&t, &remotes, "me", None, &Options::default()).unwrap();
        let titles: Vec<&str> = plan.orphans.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["Gone"]);
    }

    #[test]
    fn a_label_change_alone_writes_the_labels_and_not_the_body() {
        let mut p = page("page:a", "A", "h");
        p.labels = vec!["new".into(), "kept".into()];
        p.hash = "h+labels".into();
        let t = tree(vec![p]);
        let mut r = remote("1", "A", 3, Some(("page:a", 3)));
        r.labels = vec!["kept".into(), "old".into(), "by-hand".into()];
        if let Some(owner) = r.owner.as_mut() {
            owner.labels = vec!["kept".into(), "old".into()];
        }
        let step = change(&t, &[r.clone()]);
        assert_eq!(step.change, Change::Unchanged);
        assert_eq!(step.add_labels, ["new"]);
        assert_eq!(step.remove_labels, ["old"]);
        assert_eq!(
            describe(&t, &step),
            "update    labels [+new -old]  A (page:a)"
        );
        let owner = owner_of(&t, &t.pages[0], &step, 3, Some(&r));
        assert_eq!(owner.labels, ["kept", "new"]);
        assert_eq!(owner.hash, "h");
    }

    #[test]
    fn a_label_that_a_person_added_is_never_removed_nor_taken() {
        let mut p = page("page:a", "A", "h");
        p.labels = vec!["shared".into()];
        let t = tree(vec![p]);
        let mut r = remote("1", "A", 3, Some(("page:a", 3)));
        r.labels = vec!["shared".into(), "by-hand".into()];
        let step = change(&t, &[r.clone()]);
        assert_eq!(step.change, Change::Unchanged);
        assert!(step.add_labels.is_empty() && step.remove_labels.is_empty());
        assert!(
            owner_of(&t, &t.pages[0], &step, 3, Some(&r))
                .labels
                .is_empty()
        );
        let t = tree(vec![page("page:a", "A", "h")]);
        let step = change(&t, &[r]);
        assert!(step.remove_labels.is_empty(), "{:?}", step.remove_labels);
    }

    #[test]
    fn a_new_page_gets_all_its_labels() {
        let mut p = page("page:a", "A", "h");
        p.labels = vec!["a".into(), "b".into()];
        let t = tree(vec![p]);
        let step = change(&t, &[]);
        assert_eq!(step.change, Change::Create);
        assert_eq!(step.add_labels, ["a", "b"]);
        assert_eq!(describe(&t, &step), "create [+a +b]  A (page:a)");
    }

    #[test]
    fn a_page_that_is_not_in_the_site_cannot_be_selected() {
        let t = tree(vec![page("page:a", "A", "h")]);
        let opts = Options {
            only: vec!["nope.md".into()],
            ..Options::default()
        };
        assert!(plan(&t, &[], "me", None, &opts).is_err());
    }
}
