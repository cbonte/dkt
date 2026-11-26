use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Result, bail};
use clap::{Args as ClapArgs, Subcommand};

use crate::confluence::api::{Confluence, Parent};
use crate::confluence::check;
use crate::confluence::credentials::{self, Sources};
use crate::confluence::export::{self, Tree};
use crate::confluence::settings::{self, Settings};
use crate::confluence::sync::{self, Options, Orphans};
use crate::http::Client;

/// Options of `dkt confluence`.
#[derive(ClapArgs, Debug)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Write the pages of a site, their attachments and a manifest to a directory.
    Export(ExportArgs),
    /// Check the account, the space and the permissions before a push.
    Check(Connect),
    /// Print what a push would change, and write nothing.
    Plan(PushArgs),
    /// Write the pages of a site to a space.
    Push(PushArgs),
}

#[derive(ClapArgs, Debug)]
struct ExportArgs {
    /// Properties file of the site.
    #[arg(default_value = "dkt.toml", value_name = "FILE")]
    config: PathBuf,

    /// Directory the pages are written to. It is cleared first, if dkt made it.
    #[arg(short, long, default_value = "confluence", value_name = "DIR")]
    output: PathBuf,

    /// Keep the conditions that the table [render.NAME] of the properties admits, written as the
    /// content they hold. Without it, only what has no condition is written.
    #[arg(long, value_name = "NAME")]
    render: Option<String>,
}

#[derive(ClapArgs, Debug)]
struct Connect {
    /// Properties file of the site.
    #[arg(default_value = "dkt.toml", value_name = "FILE")]
    config: PathBuf,

    /// File whose first line is the token. Without it the token comes from the environment, the
    /// netrc file or a prompt.
    #[arg(long, value_name = "FILE")]
    token_file: Option<PathBuf>,

    /// Keep the conditions that the table [render.NAME] of the properties admits, written as the
    /// content they hold. Without it, only what has no condition is published.
    #[arg(long, value_name = "NAME")]
    render: Option<String>,
}

#[derive(ClapArgs, Debug)]
struct PushArgs {
    #[command(flatten)]
    connect: Connect,

    /// Write a page that a person edited since the last push.
    #[arg(long)]
    overwrite: bool,

    /// Take the page of the space that has the title of a page of the site.
    #[arg(long)]
    adopt: bool,

    /// Take the page ID of the space for the page PAGE of the site. It can be given several times.
    #[arg(long, value_name = "ID=PAGE", value_parser = parse_pair)]
    adopt_id: Vec<(String, String)>,

    /// What to do with the pages that the site no longer holds.
    #[arg(long, value_enum, default_value = "report")]
    orphans: Orphans,

    /// Write only this page and the pages above it: a path, or `section:NAME`. It can be given several
    /// times.
    #[arg(long, value_name = "PAGE")]
    only: Vec<String>,
}

fn parse_pair(arg: &str) -> Result<(String, String), String> {
    arg.split_once('=')
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .ok_or_else(|| format!("'{arg}' is not ID=PAGE"))
}

struct Session {
    api: Confluence,
    settings: Settings,
    me: String,
    /// The parent of the settings, read once for the run.
    parent: Option<Parent>,
}

fn connect(args: &Connect) -> Result<Session> {
    let settings = settings::read(&args.config)?;
    let sources = Sources::of_process(args.token_file.clone(), settings.host());
    let credentials = credentials::resolve(settings.kind, &sources)?;
    let client = Client::new(&settings.url, Some(credentials.auth(settings.kind)))?;
    let mut api = Confluence::new(client, settings.clone());
    let me = check::account_id(&api.current_user()?).unwrap_or_default();
    let parent = api.read_parent()?;
    Ok(Session {
        api,
        settings,
        me,
        parent,
    })
}

fn options(args: &PushArgs, session: &Session) -> Options {
    Options {
        overwrite: args.overwrite,
        adopt: args.adopt,
        adopt_ids: args.adopt_id.clone(),
        orphans: args.orphans,
        only: args.only.clone(),
        kind: session.settings.kind,
    }
}

fn plan_of(session: &Session, tree: &Tree, opts: &Options) -> Result<sync::Plan> {
    let mut remotes = session.api.pages()?;
    sync::read_attachments(tree, &mut remotes, opts, |id| session.api.attachments(id))?;
    let root = session.settings.parent.as_deref();
    let mut plan = sync::plan_with(
        tree,
        &remotes,
        &session.me,
        root,
        opts,
        &mut |parent, folder, title| session.api.folder_named(parent, folder, title),
    )?;
    // Only Confluence Cloud has folders, and a part of a site holds no orphan.
    if session.settings.kind == settings::Kind::Cloud && opts.only.is_empty() {
        plan.orphan_folders = sync::orphan_folders(tree, &plan, root, &mut |parent, folder| {
            session.api.folders_under(parent, folder)
        })?;
    }
    Ok(plan)
}

fn warn(tree: &Tree) {
    for warning in &tree.warnings {
        eprintln!("dkt confluence: {warning}");
    }
}

fn print(tree: &Tree, plan: &sync::Plan) {
    for step in &plan.steps {
        println!("{}", sync::describe(tree, step));
    }
    for orphan in &plan.orphans {
        println!("orphan    {} ({})", orphan.title, orphan.id);
    }
    for orphan in &plan.orphan_folders {
        println!("orphan    folder  {} ({})", orphan.title, orphan.id);
    }
}

pub fn run(args: &Args) -> Result<ExitCode> {
    match &args.command {
        Command::Export(export_args) => {
            let tree = export::build(&export_args.config, export_args.render.as_deref())?;
            warn(&tree);
            export::write(&tree, &export_args.output)?;
            eprintln!(
                "dkt confluence: {} pages written to {}",
                tree.pages.len(),
                export_args.output.display()
            );
        }
        Command::Check(connect_args) => {
            // A render that the properties do not declare stops the check.
            let (cfg, root) = crate::site::read_config(&connect_args.config, &[])?;
            crate::site::gate::Gate::new(&cfg, &root, connect_args.render.as_deref())?;
            let session = connect(connect_args)?;
            for line in check::run(&session.api, session.parent.as_ref())? {
                println!("{line}");
            }
        }
        Command::Plan(push) => {
            let session = connect(&push.connect)?;
            let tree = export::build(&push.connect.config, push.connect.render.as_deref())?;
            warn(&tree);
            let plan = plan_of(&session, &tree, &options(push, &session))?;
            print(&tree, &plan);
            if plan.conflicts() > 0 {
                bail!("{} page(s) conflict", plan.conflicts());
            }
        }
        Command::Push(push) => {
            let session = connect(&push.connect)?;
            let tree = export::build(&push.connect.config, push.connect.render.as_deref())?;
            warn(&tree);
            let opts = options(push, &session);
            let plan = plan_of(&session, &tree, &opts)?;
            let outcome = sync::apply(
                &session.api,
                &tree,
                &plan,
                &opts,
                session.settings.parent.as_deref(),
            )?;
            eprintln!(
                "dkt confluence: {} created, {} updated, {} unchanged",
                outcome.created, outcome.updated, outcome.unchanged
            );
            if !plan.orphans.is_empty() && opts.orphans == Orphans::Report {
                for orphan in &plan.orphans {
                    eprintln!("orphan    {} ({})", orphan.title, orphan.id);
                }
            }
            for orphan in &plan.orphan_folders {
                eprintln!("orphan    folder  {} ({})", orphan.title, orphan.id);
            }
            sync::check_clean(&outcome)?;
        }
    }
    Ok(ExitCode::SUCCESS)
}
