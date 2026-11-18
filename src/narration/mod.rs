//! The narration of slides and scenes: the clips that dkt records and the files that an author supplies.
//!
//! A `slide` or a `say` annotation speaks its `caption` with the flag `narration`, or a text with
//! `narration="text"`.
//! `audio=FILE` names a file that the author supplies instead.
//! A `[[scene]]` of a `scenes` block speaks its `steps` with `narration = true`, or 1 text for each
//! step with a list, and plays the sounds of `[sounds]` that `audio` names.
//!
//! A clip that dkt records lies in a folder `narration` beside its page.
//! `narration.lock`, beside the properties file, holds the hash of what made each clip and the hash
//! of its file.
//! `dkt narration record` asks an engine for the clips that are missing or stale.

pub mod clips;
pub mod config;
pub mod engine;
pub mod lock;
pub mod record;
pub mod text;

/// What a slide, a `say` or a step speaks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Speech {
    /// A file that the author supplies, as written, or the address that the site serves it at.
    File(String),
    /// A text that dkt records into a clip.
    Text(String),
}

/// Gives the address of the clip that a page names by its id, such as `3-2` or `flow-1`.
/// `None` when the clip has no file, and the slide or the step then has no voice.
pub type ClipHook<'a> = &'a dyn Fn(&str) -> Option<String>;
