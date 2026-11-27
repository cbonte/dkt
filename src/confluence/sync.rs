//! What a push changes in a space: the plan from the pages of a site and the pages of the space, and its application.

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Result, anyhow, bail};

use super::api::{Confluence, Owner, Place, Property, Remote, RemoteAttachment, appearance};
use super::export::{Page, Tree};
use super::settings::{Kind, Width};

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
    /// The Confluence the pages go to.
    pub kind: Kind,
}

/// What a push does to a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Create,
    /// Take a page of the space as the page of the site.
    Adopt(String),
    Update {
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
    /// The attachments to send, by name.
    pub attachments: Vec<String>,
    /// The attachments that dkt sent and that the page no longer has, by name.
    pub drop_attachments: Vec<String>,
    /// The labels to add.
    pub add_labels: Vec<String>,
    /// The labels that dkt added before and that the site no longer asks for.
    pub remove_labels: Vec<String>,
    /// The width to write, none when the page keeps the width it has.
    pub width: Option<Width>,
    /// Whether an adopted page goes under another parent.
    pub moves: bool,
    /// Whether the page is a Confluence Cloud folder, which has no body, attachment, width or label.
    pub folder: bool,
}

impl Step {
    fn labels_change(&self) -> bool {
        !self.add_labels.is_empty() || !self.remove_labels.is_empty()
    }

    fn attachments_change(&self) -> bool {
        !self.attachments.is_empty() || !self.drop_attachments.is_empty()
    }
}

/// The attachments of `page` that `remote` lacks, by name.
/// An attachment is lacking when `remote` has none of its name.
/// It is lacking too when the comment of the one of its name does not hold its hash.
/// A page without remote lacks all its attachments.
fn missing_attachments(page: &Page, remote: Option<&Remote>) -> Vec<String> {
    page.attachments
        .iter()
        .filter(|a| {
            remote.is_none_or(|r| {
                !r.attachments
                    .iter()
                    .any(|x| x.title == a.name && x.hash() == Some(a.hash.as_str()))
            })
        })
        .map(|a| a.name.clone())
        .collect()
}

/// The attachments of `remote` that dkt sent and that `page` no longer has, by name.
/// An attachment that dkt sent holds a hash in its comment.
/// An attachment without it stays, whatever its name.
fn stale_attachments(page: &Page, remote: Option<&Remote>) -> Vec<String> {
    let Some(remote) = remote else {
        return Vec::new();
    };
    remote
        .attachments
        .iter()
        .filter(|x| x.hash().is_some())
        .filter(|x| !page.attachments.iter().any(|a| a.name == x.title))
        .map(|x| x.title.clone())
        .collect()
}

/// Fills the attachments of the remotes that a page of the site may write.
/// `read` lists the attachments of a page by its identifier.
///
/// A remote is read when it has the title of the page, or when `--adopt-id` names it.
/// It is read only when the page has attachments, or when the page changed since the site marked it.
/// The other remotes keep no attachment.
pub fn read_attachments(
    tree: &Tree,
    remotes: &mut [Remote],
    opts: &Options,
    mut read: impl FnMut(&str) -> Result<Vec<RemoteAttachment>>,
) -> Result<()> {
    let only = selected(tree, &opts.only)?;
    let pages: Vec<&Page> = tree
        .pages
        .iter()
        .filter(|p| only.as_ref().is_none_or(|o| o.contains(&p.id)))
        .collect();
    let mut wanted: HashSet<String> = HashSet::new();
    for page in &pages {
        for remote in remotes.iter() {
            let named = opts.adopt_ids.iter().any(|(id, local)| {
                *id == remote.id && (*local == page.id || format!("page:{local}") == page.id)
            });
            let changed = remote
                .owner
                .as_ref()
                .is_some_and(|o| o.site == tree.site && o.hash != page.content);
            let needed = !page.attachments.is_empty() || changed;
            if needed && (named || remote.title == page.title) {
                wanted.insert(remote.id.clone());
            }
        }
    }
    for remote in remotes.iter_mut() {
        if wanted.contains(&remote.id) {
            remote.attachments = read(&remote.id)?;
        }
    }
    Ok(())
}

/// The width to write to `page`, none when it keeps the width that `remote` has.
/// Only Confluence Cloud keeps a width.
/// A page whose 2 properties of the width both hold the value of its width keeps it.
/// A page without remote takes its width.
fn width_change(page: &Page, remote: Option<&Remote>, kind: Kind) -> Option<Width> {
    let width = page.width.filter(|_| kind == Kind::Cloud)?;
    let held = remote.is_some_and(|r| {
        r.appearance
            .iter()
            .all(|p| p.as_ref().is_some_and(|p| p.value == appearance(width)))
    });
    (!held).then_some(width)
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
    /// The folders of Confluence Cloud that the site marked and no longer holds.
    /// A push reports them and never changes them.
    pub orphan_folders: Vec<Remote>,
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
            .or_else(|| {
                tree.indexes
                    .iter()
                    .find(|(src, _)| src == name)
                    .map(|(_, section)| section.as_str())
            })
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

/// Finds the folder of a title under a content of the space: `find(parent, folder, title)`, where
/// `folder` tells that the parent is a folder of the site.
pub type FindFolder<'a> = dyn FnMut(&str, bool, &str) -> Result<Option<Remote>> + 'a;

/// The plan of a push, from the pages of the site and those of the space.
/// `me` is the account that pushes.
/// A site with folders on Confluence Cloud needs `plan_with`, which finds them.
pub fn plan(
    tree: &Tree,
    remotes: &[Remote],
    me: &str,
    root: Option<&str>,
    opts: &Options,
) -> Result<Plan> {
    plan_with(tree, remotes, me, root, opts, &mut |_, _, _| Ok(None))
}

/// The step of a folder of the site on Confluence Cloud.
/// `under` is the content the folder goes under, with whether it is a folder of the site, none
/// when the plan creates it.
/// A folder of its title under it is the folder of the site.
/// It is unchanged when it has the property of the site, and adopted when it has none.
/// Without such a folder, the plan creates it.
fn folder_step(
    index: usize,
    tree: &Tree,
    under: Option<(&str, bool)>,
    find: &mut FindFolder<'_>,
) -> Result<Step> {
    let page = &tree.pages[index];
    let mut step = Step {
        page: index,
        change: Change::Create,
        remote: None,
        conflict: None,
        attachments: Vec::new(),
        drop_attachments: Vec::new(),
        add_labels: Vec::new(),
        remove_labels: Vec::new(),
        width: None,
        moves: false,
        folder: true,
    };
    let Some((parent, folder)) = under else {
        return Ok(step);
    };
    let Some(remote) = find(parent, folder, &page.title)? else {
        return Ok(step);
    };
    match remote.owner.as_ref().is_some_and(|o| o.site == tree.site) {
        true => step.change = Change::Unchanged,
        false => step.change = Change::Adopt(remote.id.clone()),
    }
    step.remote = Some(remote);
    Ok(step)
}

/// The plan of a push, from the pages of the site and those of the space.
/// `me` is the account that pushes.
/// On Confluence Cloud, `find` finds a folder of the site by its title under the content that
/// its parent stands for.
/// On Confluence Data Center, a folder of the site is a page.
pub fn plan_with(
    tree: &Tree,
    remotes: &[Remote],
    me: &str,
    root: Option<&str>,
    opts: &Options,
    find: &mut FindFolder<'_>,
) -> Result<Plan> {
    let only = selected(tree, &opts.only)?;
    // The pages of the space that the site marked, by their titles.
    // A page of the site is the page of the space that has its title.
    let owned: HashMap<&str, &Remote> = remotes
        .iter()
        .filter(|r| r.owner.as_ref().is_some_and(|o| o.site == tree.site))
        .map(|r| (r.title.as_str(), r))
        .collect();
    let by_title: HashMap<&str, &Remote> = remotes.iter().map(|r| (r.title.as_str(), r)).collect();
    let by_id: HashMap<&str, &Remote> = remotes.iter().map(|r| (r.id.as_str(), r)).collect();
    // The content of the space that each page of the site stands for, with whether it is a folder,
    // by the name of the page.
    // A page that the plan creates stands for none yet.
    let mut placed: HashMap<String, (String, bool)> = HashMap::new();
    let mut steps = Vec::new();
    for (index, page) in tree.pages.iter().enumerate() {
        if only.as_ref().is_some_and(|o| !o.contains(&page.id)) {
            continue;
        }
        if page.folder && opts.kind == Kind::Cloud {
            let under = match &page.parent {
                Some(parent) => placed
                    .get(parent)
                    .map(|(id, folder)| (id.as_str(), *folder)),
                None => match root {
                    Some(root) => Some((root, false)),
                    None => bail!(
                        "{}: a folder at the root of the space cannot be found again: give the settings a parent",
                        page.id
                    ),
                },
            };
            let step = folder_step(index, tree, under, find)?;
            if let (None, Some(remote)) = (&step.conflict, &step.remote) {
                placed.insert(page.id.clone(), (remote.id.clone(), true));
            }
            steps.push(step);
            continue;
        }
        let expected_parent: Option<String> = match &page.parent {
            Some(parent) => tree
                .pages
                .iter()
                .find(|p| p.id == *parent)
                .and_then(|p| owned.get(p.title.as_str()))
                .map(|r| r.id.clone())
                .or_else(|| {
                    placed
                        .get(parent)
                        .filter(|(_, folder)| *folder)
                        .map(|(id, _)| id.clone())
                }),
            None => root.map(str::to_string),
        };
        let parent_known = page.parent.is_none() || expected_parent.is_some();
        let adopted = opts
            .adopt_ids
            .iter()
            .find(|(_, local)| *local == page.id || format!("page:{local}") == page.id)
            .and_then(|(id, _)| by_id.get(id.as_str()).copied());
        let step = match owned.get(page.title.as_str()) {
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
                    attachments: missing_attachments(page, None),
                    drop_attachments: Vec::new(),
                    add_labels: page.labels.clone(),
                    remove_labels: Vec::new(),
                    width: width_change(page, None, opts.kind),
                    moves: false,
                    folder: false,
                };
                if let Some(remote) = adopted {
                    step.change = Change::Adopt(remote.id.clone());
                    step.attachments = missing_attachments(page, Some(remote));
                    step.drop_attachments = stale_attachments(page, Some(remote));
                    step.add_labels = missing_labels(page, Some(remote));
                    step.width = width_change(page, Some(remote), opts.kind);
                    step.remote = Some(remote.clone());
                } else if let Some(remote) = same_title {
                    let recovered = remote.owner.is_none()
                        && remote.version == 1
                        && remote.created_by.as_deref() == Some(me)
                        && remote.parent == expected_parent;
                    if recovered || opts.adopt {
                        step.change = Change::Adopt(remote.id.clone());
                        step.attachments = missing_attachments(page, Some(remote));
                        step.drop_attachments = stale_attachments(page, Some(remote));
                        step.add_labels = missing_labels(page, Some(remote));
                        step.width = width_change(page, Some(remote), opts.kind);
                        step.remote = Some(remote.clone());
                    } else {
                        step.conflict = Some(
                            "a page of the space has this title and dkt did not write it".into(),
                        );
                    }
                }
                step
            }
        };
        if let Some(remote) = &step.remote {
            placed.insert(page.id.clone(), (remote.id.clone(), false));
        }
        steps.push(step);
    }
    settle_parents(tree, &mut steps, root);
    let taken: HashSet<&str> = steps
        .iter()
        .filter_map(|s| s.remote.as_ref())
        .map(|r| r.id.as_str())
        .collect();
    let orphans = if only.is_some() {
        Vec::new()
    } else {
        remotes
            .iter()
            .filter(|r| r.owner.as_ref().is_some_and(|o| o.site == tree.site))
            .filter(|r| !taken.contains(r.id.as_str()))
            .cloned()
            .collect()
    };
    Ok(Plan {
        steps,
        orphans,
        orphan_folders: Vec::new(),
    })
}

/// Lists the folders under a content of the space: `list(parent, folder)`, where `folder` tells
/// that the parent is a folder of the site.
pub type ListFolders<'a> = dyn FnMut(&str, bool) -> Result<Vec<Remote>> + 'a;

/// The folders that the site marked and that no folder of the plan takes.
/// They are searched under the parent of the settings and under each page and folder of the plan.
/// A folder that lies elsewhere in the space is not seen.
pub fn orphan_folders(
    tree: &Tree,
    plan: &Plan,
    root: Option<&str>,
    list: &mut ListFolders<'_>,
) -> Result<Vec<Remote>> {
    let taken: HashSet<&str> = plan
        .steps
        .iter()
        .filter_map(|s| s.remote.as_ref())
        .map(|r| r.id.as_str())
        .collect();
    let mut parents: Vec<(String, bool)> =
        root.map(|r| (r.to_string(), false)).into_iter().collect();
    parents.extend(
        plan.steps
            .iter()
            .filter(|s| s.conflict.is_none())
            .filter_map(|s| s.remote.as_ref().map(|r| (r.id.clone(), s.folder))),
    );
    let mut out: Vec<Remote> = Vec::new();
    for (parent, folder) in parents {
        for found in list(&parent, folder)? {
            let marked = found.owner.as_ref().is_some_and(|o| o.site == tree.site);
            if marked && !taken.contains(found.id.as_str()) && !out.iter().any(|o| o.id == found.id)
            {
                out.push(found);
            }
        }
    }
    Ok(out)
}

/// Sets the parent change of each page that the plan adopts or updates.
/// The parent a page expects is the page of the space that its parent in the site owns or adopts.
/// A parent that the plan creates is a new page, so the page moves under it.
fn settle_parents(tree: &Tree, steps: &mut [Step], root: Option<&str>) {
    let taken: HashMap<String, String> = steps
        .iter()
        .filter(|s| s.conflict.is_none())
        .filter_map(|s| {
            let id = match &s.change {
                Change::Create => return None,
                Change::Adopt(id) => id.clone(),
                _ => s.remote.as_ref()?.id.clone(),
            };
            Some((tree.pages[s.page].id.clone(), id))
        })
        .collect();
    for step in steps.iter_mut().filter(|s| s.conflict.is_none()) {
        let Some(remote) = &step.remote else {
            continue;
        };
        let expected: Option<Option<&str>> = match &tree.pages[step.page].parent {
            Some(parent) => taken.get(parent).map(|id| Some(id.as_str())),
            None => Some(root),
        };
        let moves = expected != Some(remote.parent.as_deref());
        match &mut step.change {
            Change::Adopt(_) => step.moves = moves,
            Change::Update { body, parent } => {
                *parent = moves;
                if !*body && !moves {
                    step.change = Change::Unchanged;
                }
            }
            Change::Unchanged if moves => {
                step.change = Change::Update {
                    body: false,
                    parent: true,
                };
            }
            _ => {}
        }
    }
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
    let mut step = Step {
        page: index,
        change: Change::Unchanged,
        remote: Some(remote.clone()),
        conflict: None,
        attachments: missing_attachments(page, Some(remote)),
        drop_attachments: stale_attachments(page, Some(remote)),
        add_labels: missing_labels(page, Some(remote)),
        remove_labels: owner
            .labels
            .iter()
            .filter(|l| !page.labels.contains(l) && remote.labels.contains(l))
            .cloned()
            .collect(),
        width: width_change(page, Some(remote), opts.kind),
        moves: false,
        folder: false,
    };
    if remote.version > owner.version && !opts.overwrite {
        step.conflict = Some("a person edited the page since the last push".into());
        return step;
    }
    if remote.version < owner.version {
        step.change = Change::Redo;
        return step;
    }
    let body = owner.hash != page.content || remote.version > owner.version;
    let parent = !parent_known || remote.parent.as_deref() != expected_parent;
    if body || parent {
        step.change = Change::Update { body, parent };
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
        labels,
        property_version: previous
            .and_then(|r| r.owner.as_ref())
            .map_or(1, |o| o.property_version),
        property_id: previous
            .and_then(|r| r.owner.as_ref())
            .and_then(|o| o.property_id.clone()),
    }
}

/// Sends the attachments of `step` to the page `id`.
/// An attachment that `remote` has under the same name gets its data replaced.
/// The other attachments are added.
fn send_attachments(
    api: &Confluence,
    page: &Page,
    step: &Step,
    remote: Option<&Remote>,
    id: &str,
) -> Result<()> {
    for attachment in page
        .attachments
        .iter()
        .filter(|a| step.attachments.contains(&a.name))
    {
        let existing = remote
            .and_then(|r| r.attachments.iter().find(|x| x.title == attachment.name))
            .map(|x| x.id.as_str());
        api.attach(
            id,
            existing,
            &attachment.name,
            &attachment.bytes()?,
            &attachment.hash,
        )?;
    }
    Ok(())
}

/// Moves to the trash the attachments of `remote` that `step` drops.
/// The page no longer shows them when they go.
fn drop_attachments(api: &Confluence, step: &Step, remote: &Remote) -> Result<()> {
    for name in &step.drop_attachments {
        if let Some(x) = remote.attachments.iter().find(|x| x.title == *name) {
            api.trash_attachment(&x.id, name)?;
        }
    }
    Ok(())
}

/// Writes the width of `step` to the page `id`, whose properties of the width are `held`.
fn send_width(api: &Confluence, id: &str, step: &Step, held: &[Option<Property>; 2]) -> Result<()> {
    match step.width {
        Some(width) => api.set_width(id, width, held),
        None => Ok(()),
    }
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
    // The contents of the space that are folders of the site.
    let mut folders: HashSet<String> = HashSet::new();
    for step in &plan.steps {
        let page = &tree.pages[step.page];
        if let Some(remote) = &step.remote {
            ids.insert(page.id.clone(), remote.id.clone());
            if step.folder {
                folders.insert(remote.id.clone());
            }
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
        let result = if step.folder {
            write_folder(api, tree, page, step, parent.as_deref(), &mut outcome)
        } else {
            let under_folder = parent.as_ref().is_some_and(|p| folders.contains(p));
            let at = Place {
                parent: parent.as_deref(),
                folder: under_folder,
            };
            write(api, tree, page, step, at, &mut outcome)
        };
        match result {
            Ok(id) => {
                if step.folder {
                    folders.insert(id.clone());
                }
                ids.insert(page.id.clone(), id);
            }
            Err(error) => outcome.skipped.push(format!("{}: {error:#}", page.id)),
        }
    }
    order(api, tree, &ids, &folders, root)?;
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

/// Writes a folder of the site on Confluence Cloud.
/// A created folder and an adopted one get the property that marks them.
/// A folder has no body, attachment, width or label, so a folder that the site already marks is left as it is.
fn write_folder(
    api: &Confluence,
    tree: &Tree,
    page: &Page,
    step: &Step,
    parent: Option<&str>,
    outcome: &mut Outcome,
) -> Result<String> {
    match &step.change {
        Change::Create => {
            let Some(parent) = parent else {
                bail!("a folder goes under a page or a folder");
            };
            let id = api.create_folder(&page.title, parent)?;
            let owner = owner_of(tree, page, step, 1, None);
            api.mark_folder(&id, &owner)?;
            outcome.created += 1;
            Ok(id)
        }
        Change::Adopt(_) => {
            let remote = step
                .remote
                .as_ref()
                .expect("an adopted folder has a remote");
            let owner = owner_of(tree, page, step, remote.version, Some(remote));
            api.mark_folder(&remote.id, &owner)?;
            outcome.updated += 1;
            Ok(remote.id.clone())
        }
        _ => {
            let remote = step.remote.as_ref().expect("a kept folder has a remote");
            outcome.unchanged += 1;
            Ok(remote.id.clone())
        }
    }
}

fn write(
    api: &Confluence,
    tree: &Tree,
    page: &Page,
    step: &Step,
    at: Place<'_>,
    outcome: &mut Outcome,
) -> Result<String> {
    // The attachments are sent before the property is written.
    // A property never holds the hash of a page whose attachments were not all sent.
    //
    // The width is written last, once the page exists and holds its body.
    // Its properties do not change the version of the page.
    match &step.change {
        Change::Create => {
            let created = api.create(&page.title, &page.body, at)?;
            send_attachments(api, page, step, None, &created.id)?;
            send_labels(api, &created.id, step)?;
            let owner = owner_of(tree, page, step, created.version, None);
            api.mark(&created.id, &owner, false)?;
            send_width(api, &created.id, step, &created.appearance)?;
            outcome.created += 1;
            Ok(created.id)
        }
        Change::Adopt(_) | Change::Update { .. } | Change::Redo => {
            let remote = step.remote.as_ref().expect("a written page has a remote");
            let version = remote.version + 1;
            let owner = owner_of(tree, page, step, version, Some(remote));
            send_attachments(api, page, step, Some(remote), &remote.id)?;
            api.mark(&remote.id, &owner, remote.owner.is_some())?;
            send_labels(api, &remote.id, step)?;
            api.update(&remote.id, version, &page.title, &page.body, at)?;
            drop_attachments(api, step, remote)?;
            send_width(api, &remote.id, step, &remote.appearance)?;
            outcome.updated += 1;
            Ok(remote.id.clone())
        }
        Change::Unchanged => {
            let remote = step
                .remote
                .as_ref()
                .expect("an unchanged page has a remote");
            if step.attachments_change() || step.labels_change() {
                send_attachments(api, page, step, Some(remote), &remote.id)?;
                send_labels(api, &remote.id, step)?;
                let owner = owner_of(tree, page, step, remote.version, Some(remote));
                api.mark(&remote.id, &owner, true)?;
                drop_attachments(api, step, remote)?;
            }
            send_width(api, &remote.id, step, &remote.appearance)?;
            if step.attachments_change() || step.labels_change() || step.width.is_some() {
                outcome.updated += 1;
            } else {
                outcome.unchanged += 1;
            }
            Ok(remote.id.clone())
        }
    }
}

/// Puts the pages and the folders of the site in the order of their weights, under each page or folder.
/// The contents of the space that the site does not write keep their places.
/// `folders` names the contents of the space that are folders of the site.
fn order(
    api: &Confluence,
    tree: &Tree,
    ids: &HashMap<String, String>,
    folders: &HashSet<String>,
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
            .children(&parent, folders.contains(&parent))?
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

/// A line that says what the plan does to a page or to a folder.
/// A folder line says `folder` after what the plan does.
/// It names the attachments to send in brackets, then the labels it adds and removes.
/// An `update` line names the width when it changes.
/// A line that writes the whole page, `create`, `adopt` or an interrupted push, does not name it.
pub fn describe(tree: &Tree, step: &Step) -> String {
    let page = &tree.pages[step.page];
    if step.folder && step.conflict.is_none() {
        let verb = match &step.change {
            Change::Create => "create",
            Change::Adopt(_) => "adopt",
            _ => "unchanged",
        };
        return format!("{verb:<10}folder  {} ({})", page.title, page.id);
    }
    let files = step.attachments_change().then(|| {
        let names: Vec<String> = step
            .attachments
            .iter()
            .cloned()
            .chain(step.drop_attachments.iter().map(|n| format!("-{n}")))
            .collect();
        format!("attachments [{}]", names.join(" "))
    });
    let mut what = match (&step.conflict, &step.change) {
        (Some(reason), _) => format!("conflict  {reason}"),
        (None, Change::Create) => match &files {
            Some(files) => format!("create    {files}"),
            None => "create".to_string(),
        },
        (None, Change::Adopt(_)) => {
            let parts: Vec<String> = step
                .moves
                .then(|| "parent".to_string())
                .into_iter()
                .chain(files)
                .collect();
            match parts.is_empty() {
                true => "adopt".to_string(),
                false => format!("adopt     {}", parts.join(", ")),
            }
        }
        (None, Change::Redo) => match &files {
            Some(files) => format!("update    interrupted push, {files}"),
            None => "update    interrupted push".to_string(),
        },
        (None, Change::Update { body, parent }) => {
            let mut parts: Vec<String> = Vec::new();
            if *body {
                parts.push("body".into());
            }
            if *parent {
                parts.push("parent".into());
            }
            parts.extend(files);
            if step.width.is_some() {
                parts.push("width".into());
            }
            if step.labels_change() {
                parts.push("labels".into());
            }
            format!("update    {}", parts.join(", "))
        }
        (None, Change::Unchanged) => {
            let mut parts: Vec<String> = files.into_iter().collect();
            if step.width.is_some() {
                parts.push("width".into());
            }
            if step.labels_change() {
                parts.push("labels".into());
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
            folder: false,
            body_file: String::new(),
            body: String::new(),
            hash: hash.into(),
            content: hash.into(),
            labels: Vec::new(),
            width: None,
            attachments: Vec::new(),
        }
    }

    fn tree(pages: Vec<Page>) -> Tree {
        Tree {
            site: "T".into(),
            pages,
            warnings: Vec::new(),
            indexes: Vec::new(),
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
                labels: Vec::new(),
                property_version: 1,
                property_id: None,
            }),
            labels: Vec::new(),
            attachments: Vec::new(),
            appearance: [None, None],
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
    fn a_page_adopted_under_another_parent_moves() {
        let mut child = page("page:a", "A", "h");
        child.parent = Some("section:s".into());
        let t = tree(vec![page("section:s", "S", "h"), child]);
        let opts = Options {
            adopt: true,
            ..Options::default()
        };
        let under = |parent: &str| {
            let mut s = remote("10", "S", 2, None);
            s.parent = Some("R".into());
            let mut a = remote("11", "A", 2, None);
            a.parent = Some(parent.into());
            plan(&t, &[s, a], "me", Some("R"), &opts).unwrap()
        };
        let moved = under("R");
        assert!(!moved.steps[0].moves && moved.steps[1].moves);
        assert_eq!(
            describe(&t, &moved.steps[1]),
            "adopt     parent  A (page:a)"
        );
        assert_eq!(describe(&t, &moved.steps[0]), "adopt  S (section:s)");
        assert!(!under("10").steps[1].moves);
    }

    #[test]
    fn a_page_under_a_parent_adopted_by_the_same_plan_keeps_its_place() {
        let mut child = page("page:a", "A", "h");
        child.parent = Some("section:s".into());
        let t = tree(vec![page("section:s", "S", "h"), child]);
        let mut a = remote("11", "A", 3, Some(("page:a", 3)));
        a.parent = Some("10".into());
        let opts = Options {
            adopt: true,
            ..Options::default()
        };
        let plan = plan(&t, &[remote("10", "S", 2, None), a], "me", None, &opts).unwrap();
        assert_eq!(plan.steps[1].change, Change::Unchanged);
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
    fn a_page_is_found_by_its_title_whatever_its_file() {
        let t = tree(vec![page("page:01-guide/02-a.md", "A", "h")]);
        let remotes = [remote("1", "A", 3, Some(("page:guide/a.md", 3)))];
        let plan = plan(&t, &remotes, "me", None, &Options::default()).unwrap();
        assert_eq!(plan.steps[0].change, Change::Unchanged);
        assert!(plan.steps[0].conflict.is_none());
        assert!(plan.orphans.is_empty());
    }

    #[test]
    fn a_new_title_makes_a_new_page_and_leaves_the_old_one_orphan() {
        let t = tree(vec![page("page:a", "B", "h")]);
        let remotes = [remote("1", "A", 3, Some(("page:a", 3)))];
        let plan = plan(&t, &remotes, "me", None, &Options::default()).unwrap();
        assert_eq!(plan.steps[0].change, Change::Create);
        let titles: Vec<&str> = plan.orphans.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["A"]);
        let opts = Options {
            adopt_ids: vec![("1".into(), "a".into())],
            ..Options::default()
        };
        let plan = super::plan(&t, &remotes, "me", None, &opts).unwrap();
        assert_eq!(plan.steps[0].change, Change::Adopt("1".into()));
        assert!(plan.orphans.is_empty(), "--adopt-id keeps the page");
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

    fn with_attachment(mut p: Page, name: &str, hash: &str) -> Page {
        p.attachments.push(super::super::export::Attachment {
            name: name.into(),
            path: Default::default(),
            drawn: Some(String::new()),
            file: String::new(),
            hash: hash.into(),
        });
        p
    }

    fn attached(mut r: Remote, name: &str, comment: &str) -> Remote {
        r.attachments.push(RemoteAttachment {
            id: format!("att-{name}"),
            title: name.into(),
            comment: comment.into(),
        });
        r
    }

    #[test]
    fn an_attachment_is_sent_unless_its_comment_holds_its_hash() {
        let t = tree(vec![with_attachment(
            page("page:a", "A", "h"),
            "a.svg",
            "x",
        )]);
        let r = remote("1", "A", 3, Some(("page:a", 3)));
        let sent = |r: Remote| change(&t, &[r]).attachments;
        assert!(sent(attached(r.clone(), "a.svg", "dkt sha256:x")).is_empty());
        assert_eq!(
            sent(attached(r.clone(), "a.svg", "dkt sha256:y")),
            ["a.svg"]
        );
        assert_eq!(sent(attached(r.clone(), "a.svg", "")), ["a.svg"]);
        assert_eq!(sent(attached(r.clone(), "a.svg", "x")), ["a.svg"]);
        assert_eq!(
            sent(attached(r.clone(), "b.svg", "dkt sha256:x")),
            ["a.svg"]
        );
        assert_eq!(sent(r), ["a.svg"]);
    }

    #[test]
    fn an_interrupted_push_sends_the_attachments_that_the_space_lacks() {
        let t = tree(vec![with_attachment(
            page("page:a", "A", "h"),
            "a.svg",
            "x",
        )]);
        let r = attached(remote("1", "A", 3, Some(("page:a", 4))), "a.svg", "");
        let step = change(&t, &[r]);
        assert_eq!(step.change, Change::Redo);
        assert_eq!(
            describe(&t, &step),
            "update    interrupted push, attachments [a.svg]  A (page:a)"
        );
    }

    #[test]
    fn the_plan_lines_name_the_attachments_to_send() {
        let mut p = with_attachment(page("page:a", "A", "h"), "a.svg", "x");
        p = with_attachment(p, "b.png", "y");
        p.labels = vec!["new".into()];
        let t = tree(vec![p]);
        let step = change(&t, &[]);
        assert_eq!(
            describe(&t, &step),
            "create    attachments [a.svg b.png] [+new]  A (page:a)"
        );
        let mut r = remote("1", "A", 3, Some(("page:a", 3)));
        r.labels = vec!["new".into()];
        let r = attached(r, "a.svg", "dkt sha256:x");
        let step = change(&t, std::slice::from_ref(&r));
        assert_eq!(
            describe(&t, &step),
            "update    attachments [b.png]  A (page:a)"
        );
        let mut moved = r.clone();
        if let Some(owner) = moved.owner.as_mut() {
            owner.hash = "old".into();
        }
        moved.labels.clear();
        let step = change(&t, &[moved]);
        assert_eq!(
            describe(&t, &step),
            "update    body, attachments [b.png], labels [+new]  A (page:a)"
        );
        let mut hand = attached(remote("2", "A", 1, None), "a.svg", "dkt sha256:x");
        hand.created_by = Some("someone".into());
        let opts = Options {
            adopt: true,
            ..Options::default()
        };
        let step = plan(&t, &[hand], "me", None, &opts)
            .unwrap()
            .steps
            .remove(0);
        assert_eq!(
            describe(&t, &step),
            "adopt     attachments [b.png] [+new]  A (page:a)"
        );
    }

    #[test]
    fn the_attachments_are_read_for_the_pages_that_have_some() {
        let t = tree(vec![
            with_attachment(page("page:a", "A", "h"), "a.svg", "x"),
            page("page:b", "B", "h"),
        ]);
        let mut remotes = vec![
            remote("1", "A", 1, Some(("page:a", 1))),
            remote("2", "B", 1, Some(("page:b", 1))),
            remote("3", "C", 1, None),
        ];
        let mut asked = Vec::new();
        read_attachments(&t, &mut remotes, &Options::default(), |id| {
            asked.push(id.to_string());
            Ok(vec![RemoteAttachment {
                id: "att".into(),
                title: "a.svg".into(),
                comment: "dkt sha256:x".into(),
            }])
        })
        .unwrap();
        assert_eq!(asked, ["1"]);
        assert_eq!(remotes[0].attachments.len(), 1);
        assert!(remotes[1].attachments.is_empty());
    }

    /// `remote` with both properties of the width holding `value`.
    fn wide(mut remote: Remote, value: &str) -> Remote {
        let held = Some(Property {
            value: value.into(),
            version: 1,
        });
        remote.appearance = [held.clone(), held];
        remote
    }

    #[test]
    fn the_width_changes_when_a_property_lacks_its_value() {
        let mut p = page("page:a", "A", "h");
        p.width = Some(Width::Full);
        let t = tree(vec![p]);
        let r = remote("1", "A", 3, Some(("page:a", 3)));
        let step = change(&t, &[wide(r.clone(), "full-width")]);
        assert_eq!((step.change, step.width), (Change::Unchanged, None));
        let step = change(&t, &[wide(r.clone(), "fixed-width")]);
        assert_eq!(step.width, Some(Width::Full));
        assert_eq!(describe(&t, &step), "update    width  A (page:a)");
        let mut half = wide(r.clone(), "full-width");
        half.appearance[1] = None;
        assert_eq!(change(&t, &[half]).width, Some(Width::Full));
        let step = change(&t, &[]);
        assert_eq!(step.width, Some(Width::Full));
        assert_eq!(describe(&t, &step), "create  A (page:a)");
        let opts = Options {
            kind: Kind::Datacenter,
            ..Options::default()
        };
        let step = plan(&t, &[r], "me", None, &opts).unwrap().steps.remove(0);
        assert_eq!((step.change, step.width), (Change::Unchanged, None));
    }

    #[test]
    fn the_width_joins_the_parts_of_an_update_before_the_labels() {
        let mut p = page("page:a", "A", "new");
        p.width = Some(Width::Fixed);
        p.labels = vec!["doc".into()];
        let t = tree(vec![p]);
        let step = change(&t, &[remote("1", "A", 3, Some(("page:a", 3)))]);
        assert_eq!(
            describe(&t, &step),
            "update    body, width, labels [+doc]  A (page:a)"
        );
    }

    /// A folder of the site under `parent`.
    fn folder(id: &str, title: &str, parent: Option<&str>) -> Page {
        let mut p = page(id, title, "");
        p.folder = true;
        p.parent = parent.map(str::to_string);
        p
    }

    /// The plan of `t` on Confluence Cloud under the page `R`, with `found` as the folders of the space.
    fn folder_plan(t: &Tree, remotes: &[Remote], found: &[Remote]) -> (Plan, Vec<String>) {
        let mut asked = Vec::new();
        let plan = plan_with(
            t,
            remotes,
            "me",
            Some("R"),
            &Options::default(),
            &mut |parent, folder, title| {
                asked.push(format!("{parent} {folder} {title}"));
                Ok(found
                    .iter()
                    .find(|r| r.title == title && r.parent.as_deref() == Some(parent))
                    .cloned())
            },
        )
        .unwrap();
        (plan, asked)
    }

    /// A folder of the space under `parent`, marked as the page `owner` of the site when given.
    fn remote_folder(id: &str, title: &str, parent: &str, owner: Option<&str>) -> Remote {
        let mut r = remote(id, title, 1, owner.map(|o| (o, 1)));
        r.parent = Some(parent.into());
        r
    }

    #[test]
    fn a_folder_is_created_adopted_or_kept() {
        let mut child = page("page:x", "X", "h");
        child.parent = Some("section:poc".into());
        let t = tree(vec![folder("section:poc", "Poc", None), child]);
        let (plan, asked) = folder_plan(&t, &[], &[]);
        assert_eq!(asked, ["R false Poc"]);
        assert_eq!(plan.steps[0].change, Change::Create);
        assert!(plan.steps[0].folder);
        assert_eq!(
            describe(&t, &plan.steps[0]),
            "create    folder  Poc (section:poc)"
        );
        assert_eq!(plan.steps[1].change, Change::Create);
        let found = [remote_folder("9", "Poc", "R", None)];
        let (plan, _) = folder_plan(&t, &[], &found);
        assert_eq!(plan.steps[0].change, Change::Adopt("9".into()));
        assert!(!plan.steps[0].moves);
        assert_eq!(
            describe(&t, &plan.steps[0]),
            "adopt     folder  Poc (section:poc)"
        );
        let found = [remote_folder("9", "Poc", "R", Some("section:poc"))];
        let mut x = remote("11", "X", 3, Some(("page:x", 3)));
        x.parent = Some("9".into());
        let (plan, _) = folder_plan(&t, &[x], &found);
        assert_eq!(plan.steps[0].change, Change::Unchanged);
        assert_eq!(
            describe(&t, &plan.steps[0]),
            "unchanged folder  Poc (section:poc)"
        );
        assert_eq!(
            plan.steps[1].change,
            Change::Unchanged,
            "a page under a kept folder stays"
        );
        let found = [remote_folder("9", "Poc", "R", Some("section:other"))];
        let (plan, _) = folder_plan(&t, &[], &found);
        assert_eq!(
            plan.steps[0].change,
            Change::Unchanged,
            "a folder is found by its title, whatever source marked it"
        );
        let mut other = remote_folder("9", "Poc", "R", None);
        other.owner = Some(Owner {
            site: "Other".into(),
            ..remote("9", "Poc", 1, Some(("section:poc", 1)))
                .owner
                .unwrap()
        });
        let (plan, _) = folder_plan(&t, &[], &[other]);
        assert_eq!(plan.steps[0].change, Change::Adopt("9".into()));
    }

    #[test]
    fn a_folder_is_found_under_the_folder_or_the_page_of_its_parent() {
        let t = tree(vec![
            folder("section:poc", "Poc", None),
            folder("page:poc/2026/index.md", "2026", Some("section:poc")),
            folder("page:poc/2027/index.md", "2027", Some("section:poc")),
        ]);
        let found = [
            remote_folder("9", "Poc", "R", Some("section:poc")),
            remote_folder("10", "2026", "9", None),
        ];
        let (plan, asked) = folder_plan(&t, &[], &found);
        assert_eq!(asked, ["R false Poc", "9 true 2026", "9 true 2027"]);
        assert_eq!(plan.steps[1].change, Change::Adopt("10".into()));
        assert_eq!(plan.steps[2].change, Change::Create);
        let t = tree(vec![
            folder("section:poc", "Poc", None),
            folder("page:poc/2026/index.md", "2026", Some("section:poc")),
        ]);
        let (_, asked) = folder_plan(&t, &[], &[]);
        assert_eq!(asked, ["R false Poc"], "a folder under a new folder is new");
        let mut p = page("page:a/index.md", "A", "h");
        p.parent = None;
        let t = tree(vec![
            p,
            folder("page:a/b/index.md", "B", Some("page:a/index.md")),
        ]);
        let (_, asked) = folder_plan(
            &t,
            &[remote("5", "A", 1, Some(("page:a/index.md", 1)))],
            &[],
        );
        assert_eq!(asked, ["5 false B"]);
    }

    #[test]
    fn a_folder_on_data_center_is_planned_as_a_page() {
        let t = tree(vec![folder("section:poc", "Poc", None)]);
        let opts = Options {
            kind: Kind::Datacenter,
            ..Options::default()
        };
        let plan = plan_with(&t, &[], "me", None, &opts, &mut |_, _, _| {
            panic!("Data Center has no folders")
        })
        .unwrap();
        assert!(!plan.steps[0].folder);
        assert_eq!(describe(&t, &plan.steps[0]), "create  Poc (section:poc)");
    }

    #[test]
    fn a_folder_at_the_root_of_a_cloud_space_cannot_be_found_again() {
        let t = tree(vec![folder("section:poc", "Poc", None)]);
        let error = plan(&t, &[], "me", None, &Options::default()).unwrap_err();
        assert!(
            error.to_string().contains("give the settings a parent"),
            "{error}"
        );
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

    #[test]
    fn the_index_of_a_section_names_its_section() {
        let mut child = page("page:docs/a.md", "A", "h");
        child.parent = Some("section:docs".into());
        let mut t = tree(vec![page("section:docs", "Docs", "h"), child]);
        t.indexes = vec![("docs/index.md".into(), "section:docs".into())];
        let opts = Options {
            only: vec!["docs/index.md".into()],
            ..Options::default()
        };
        let plan = plan(&t, &[], "me", None, &opts).unwrap();
        let ids: Vec<&str> = plan
            .steps
            .iter()
            .map(|s| t.pages[s.page].id.as_str())
            .collect();
        assert_eq!(ids, ["section:docs"]);
    }
}
