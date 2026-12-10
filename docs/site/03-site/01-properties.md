# Properties

The properties file says what a site is, and which documents it serves.

## What the documents give

| The site needs      | It comes from                                                                     |
| ------------------- | --------------------------------------------------------------------------------- |
| title of a page     | the first level one heading                                                       |
| its description     | the paragraph that directly follows it                                            |
| anchors             | the ones GitHub gives, so a link written for GitHub holds                         |
| links between pages | the relative links of the documents, such as `guides/a.md#start`                  |
| anything else       | a [site annotation](../01-commands/05-html.md#annotations) or the properties file |

A relative link to a served document becomes a link to its page, with its anchor.  
A link to a file of an asset directory points to where the site serves it.  
A link to any other file is a [cited file](#cited-files), which the site serves alone.  
A link to a document that the site does not serve is refused by the check as `link-unserved`, since it would leave the site.  
A link to a file that an asset directory leaves out is refused the same way.  
`[lint] disable = ["link-unserved"]` leaves such a link as written.  
A target without an extension that does not exist is left as written, and the check reports it.

## Cited files

A cited file is a local file that a page points at.

| The page writes                       | Cites                     |
| ------------------------------------- | ------------------------- |
| `![screen](img/screen.png)`           | an image                  |
| `<!-- site: figure src=img/a.png -->` | the image of a figure     |
| `music=pad.ogg`, `audio=intro.mp3`    | a sound                   |
| `[the demo](media/demo.mp4)`          | a video                   |
| `[the manual](files/manual.pdf)`      | a file that is not a page |

The site serves each cited file alone, with no `[[asset]]` entry.  
The folder of the site is the `dir` of `[site]`, or the folder of the properties file for a site with a list of pages.  
A cited file is written at its path from that folder, below the root of the output.  
Its path keeps the names of the folders as they are written.  
The link of the page becomes the address of the file, so the same link works on GitHub and on the site.

| In the folder `docs` of the site | Served at                          |
| -------------------------------- | ---------------------------------- |
| `guide/install.md`               | `/guide/install/`, a page          |
| `guide/img/screen.png`           | `/guide/img/screen.png`, its image |

| Case                                            | The build                                                                                        |
| ----------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| a file that several pages cite                  | writes it once                                                                                   |
| a file of the folder that no page cites         | does not write it                                                                                |
| a file that an `[[asset]]` directory serves     | leaves it to the directory, at the address of the directory                                      |
| a sound                                         | ends its address with the version of the file, as [Sound](../04-widgets/03-sound.md#files) tells |
| a file with a twin in the language of the build | serves the twin beside it, and every language shares both                                        |
| a file cited only under a condition             | follows the render, as [Conditions](09-conditions.md#files) tells                                |

These citations stop the build, each with the document and the target.

| Case                                                               | The message says                                    |
| ------------------------------------------------------------------ | --------------------------------------------------- |
| a file that does not exist                                         | it does not exist                                   |
| a path that climbs out of the folder of the site                   | it lies outside the folder, and names `[[asset]]`   |
| a symbolic link to a file outside the folder of the site           | it leads outside the folder through a symbolic link |
| a file at an address where an `[[asset]]` directory serves another | the address and the other file                      |
| a file at a path where the output already holds another file       | the path                                            |

These targets are not cited files.

| Target                                                       | Becomes                                          |
| ------------------------------------------------------------ | ------------------------------------------------ |
| an address, such as `https://host/a.png` or `mailto:`        | itself                                           |
| an anchor, such as `#install`                                | itself                                           |
| an address of the site, such as `/media/a.mp3`               | itself                                           |
| a document, such as `other.md`                               | a link to its page, or a `link-unserved` finding |
| a folder, or a target without an extension that is not there | itself                                           |
| a path in raw HTML, such as `<img src="a.png">`              | itself                                           |

`[[asset]]` serves a directory whole.  
It stays for these files:

- the files that a template names by their address, such as an icon
- the files of a folder outside the folder of the site

## A folder as a site

The key `dir` of `[site]` names the folder of the site.

| In the folder                      | Gives                                                              |
| ---------------------------------- | ------------------------------------------------------------------ |
| `index.md`                         | the home page, with the title and the description of the site      |
| another `.md` document             | a page outside any section, in the menu at its place in the folder |
| a subfolder that holds a document  | a section of the name of the subfolder, titled by its `index.md`   |
| any other file                     | a [cited file](#cited-files) when a page cites it                  |

A subfolder holds a document when a `.md` file lies in it or in a folder below it.  
A subfolder without one is no section, and it stays out of the menu.  
A `[[section]]` whose `dir` is the subfolder keeps it a section.  
A `[[section]]` without `dir` stands for the subfolder of its `name`.

The annotation `template` of an `index.md` names the template of its page and of every page below it.
A deeper `index.md`, or a page, that names another template wins for what it holds.
The home page uses `index.html` unless its `index.md` names another.

```toml
[site]
dir = "docs/site"
```

## A folder as a section

The key `dir` of a `[[section]]` names a folder of documents.

| In the folder                                 | Gives                                                             |
| --------------------------------------------- | ----------------------------------------------------------------- |
| a `.md` document                              | a page of the section                                             |
| `index.md` or `README.md` of the folder       | the index page of the section, with its title and its description |
| a subfolder with an `index.md`                | a page, whose body is that `index.md`                             |
| an `index.md` with the flag `folder`          | a [folder](#folders), with a title and no page                    |
| a `.md` document of that subfolder            | a page below the page of the subfolder                            |
| a subfolder with documents and no index       | an error that names the subfolder, and the build stops            |
| a subfolder with no `.md` file in it or below | nothing, its files are [cited files](#cited-files)                |

A subfolder is read with the same rules at any depth.  
The pages of a folder come in the [order of the folder](#the-order-of-a-folder).  
A name that starts with a dot is left out.

The address of a page is its path in the folder, below the address of the section, as it is written.  
dkt keeps the numbers and the capitals of the names.  
A page without a title in its properties or a level 1 heading takes the name of its file without the extension.

| In the folder of the section `guide` | Address                             |
| ------------------------------------ | ----------------------------------- |
| `01-start.md`                        | `/guide/01-start/`                  |
| `02-apis/index.md`                   | `/guide/02-apis/`                   |
| `02-apis/03-availability.md`         | `/guide/02-apis/03-availability/`   |
| `03-status/availability/index.md`    | `/guide/03-status/availability/`    |

2 documents of the same name in 2 folders get 2 addresses.

The section has a side menu and a pager, and an entry in the menu of the site, unless the properties say otherwise.  
The entries of the folders come before the `[[nav]]` entries.

```toml
[[section]]
name = "docs"
dir = "docs/site"
```

## The menu

The tables `[[nav]]`, `[[section]]` and `[[page]]` of the properties file say which pages the site serves, in which sections and in which order.

| Table         | Gives                                                              |
| ------------- | ------------------------------------------------------------------ |
| `[[section]]` | a section, with its pages, and an `index` document as its own page |
| `[[page]]`    | a page, or the pages of a `glob`, in the section it names          |
| `[[nav]]`     | an entry of the menu of the site, current in the section it names  |

A section with a `dir` takes its pages from a folder.  
The pages of a `[[page]]` come in the order written, after the pages of the `dir` of their section.  
The key `index` names the document that is the page of the section.  
The template of the section shows it as `page`, and it is not listed among the pages.  
A document may be written as `NAME:path`, for a tree of [sources](../01-commands/08-site.md#trees-of-sources).

## The tree of a section

The pages of a section form a tree that their addresses give.

| Page                     | Sits under                                                  |
| ------------------------ | ----------------------------------------------------------- |
| a page of the section    | the page whose address is the longest one above its address |
| a page with no such page | the index page of the section                               |

`/guide/apis/availability/` sits under `/guide/apis/`.  
`/guide/apis/` sits under the index page `/guide/`.  
A `[[page]]` with a `url` takes its place in the tree by that address.  
A page whose address has no page above it in its section sits under the index page, as `/guide/a/b/` does when `/guide/a/` is no page.

| Theme or export   | Shows the tree                                                                    |
| ----------------- | --------------------------------------------------------------------------------- |
| side menu         | every top page, and the pages below the page shown and below each page above it   |
| pager             | the pages in depth-first order: a page, the pages below it, then its next sibling |
| page of a section | the top pages in the docs theme, the whole tree in the paper and plain themes     |
| embed manifest    | each page with the pages below it as `children`                                   |
| Confluence        | each page under the page above it, a top page under the page of its section       |

A template reads `site.sections.NAME.tree`, the top pages, each with the pages below it as `children`.  
It reads `site.sections.NAME.pages`, the pages in depth-first order.  
`page.trail` lists the addresses of the pages above the page shown and its own, outer first.

An entry of the menu is marked as the current one on its own page and on every page whose address starts with its address.  
The label of a page in the menu is its `nav-title`, or its title.

## The order of a folder

The links of the `index.md` or `README.md` of a folder set the order of its documents and of its subfolders.

```
# Guide

- [Install](install.md)
- [The APIs](apis/)
- [Get started](start.md)
```

| Link of the index                          | Effect                                                      |
| ------------------------------------------ | ----------------------------------------------------------- |
| `install.md`, `./install.md#run`           | places the document                                         |
| `apis/`, `apis/index.md`, `apis/README.md` | places the subfolder, whose own `index.md` orders its pages |
| an anchor alone, an address, a deeper path | nothing                                                     |

The first link to an entry places it.  
The entries that the index does not link follow, in the order of their names.  
The `index.md` of the folder of the site orders the pages and the sections of the top.  
A number at the start of a name sets no order and stays in the address.  
The menu, the pager, the search, the manifest of an embed build and Confluence follow that order.

An `index.md` that links its pages lists them already.  
The page of its section then shows no list of its own, on the site and on Confluence.  
A folder shows no text, so its section keeps the list that dkt draws.

## Folders

The flag `folder` of a `page` annotation makes the `index.md` of a folder a folder.  
A folder has a title and the pages below it, and no page of its own.

```
<!-- site: page folder -->
# Poc & Design
```

| Rule    | Effect                                                             |
| ------- | ------------------------------------------------------------------ |
| where   | the `index.md` of the folder of a section, or of a folder below it |
| title   | the first heading of level 1 of the `index.md`                     |
| content | the heading, annotations, comments and the links that order it     |
| address | none, and the pages below it keep the addresses of their paths     |
| order   | its place in the [order of its folder](#the-order-of-a-folder)     |

The flag on any other document stops the build and names the document.  
An `index.md` with the flag and any other content than links stops the build and names the file.  
A link to the `index.md` of a folder is a link to a file that the site does not serve.

| Theme or export   | Shows a folder                                                                       |
| ----------------- | ------------------------------------------------------------------------------------ |
| HTML file         | none                                                                                 |
| side menu         | its title without a link, open when the page shown is below it                       |
| pager             | nothing, the pager goes on to the first page below it                                |
| page of a section | its title without a link, then the pages below it                                    |
| embed manifest    | an entry without `url`, with the pages below it as `children`                        |
| Confluence        | a [folder](../01-commands/02-confluence.md#folders), or an empty page on Data Center |

`site/poc-design/2026/credentials-api.md` has the address `/poc-design/2026/credentials-api/` when `2026/index.md` is a folder.  
A section whose `index.md` is a folder gets the page of a section without an index document.  
That page shows the title of the section and lists its top pages.  
A template reads `p.folder`, true for a folder of `site.sections.NAME.tree`.  
`site.sections.NAME.pages` leaves the folders out.

## The properties file

It is a TOML file.

| Table           | What it says                                                                                                                                            |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `[site]`        | `dir`, `title`, `description`, `base_url`, `templates`, `static`, `theme`, `search`, `previews`, `llms`, `versions`, `latest`, `languages`              |
| `[[nav]]`       | a menu entry: `name`, `url`, and `section` to keep it current in a section                                                                              |
| `[home]`        | the page at the root: a `src` document that the template shows, and its `template`                                                                      |
| `[[section]]`   | pages with an index of their own: `name`, `url`, `title`, `description`, `template`, `sidebar`, `pager`, `index`, `dir`                                 |
| `[[page]]`      | documents to serve: a `src`, a file or an address, with its `url` and `title`, or a `glob` such as `docs/guides/*.md`, and their `section` and `format` |
| `[[asset]]`     | a directory that the site serves whole: `src`, the `url` it is served at, and `exclude`, the patterns it leaves out                                     |
| `[[mirror]]`    | an address that the documents write for a file of another tree: `url`, and the `src` directory of the tree                                              |
| `[colors]`      | `light` and `dark`, tables of colours that replace those of the theme                                                                                   |
| `[lint]`        | `disable`, `enable` and `stale_after`, for the check that runs first and for [lint](../01-commands/06-lint.md)                                          |
| `[fmt]`         | `width` and `bullet`, the defaults of [fmt](../01-commands/04-fmt.md)                                                                                   |
| `[toc]`         | `min_depth`, `max_depth`, `bullet` and `marker`, the defaults of [toc](../01-commands/09-toc.md)                                                        |
| `[narration]`   | how the voice of slides and scenes is recorded, as [narration](../01-commands/10-narration.md) tells                                                    |
| `[reader]`      | the attributes of a reader, each with the values it allows, as [Conditions](09-conditions.md) tells                                                     |
| `[conditions]`  | each condition by its name: `if`, the expression                                                                                                        |
| `[render.NAME]` | `conditions`, the conditions that `--render NAME` admits                                                                                                |
| `[data]`        | anything, read by the templates as `data`                                                                                                               |

A key that `[site]`, a `[[section]]` or a `[[page]]` does not have stops the build, and the message lists the keys of the table.

For a `glob`, `section` puts the pages in a section and in its address.  
The pages of a `glob` come in the [order of their folder](#the-order-of-a-folder), whose index document matches the pattern and is a page too.  
The pages of a `src` come in the order they are written.  

The address of a page is its `url`, or the section and the name of its file.  
2 pages with the same address stop the build, and the `url` of one of them tells them apart.

The `title` of a `src` page replaces the first level one heading of its document, which is how a site shortens the title of a document that repeats the name of its section.  
The title of the section comes after it in the title of the browser and in the search, so that the same page of 2 sections can be told apart.

The `format` of a page says how its file is written.  
It is `markdown`, `rst` for reStructuredText, `asciidoc` for AsciiDoc, `openapi` for an OpenAPI description, or `haproxy` for a documentation text of HAProxy.  
A document that is not Markdown is converted before the check and the build.  
The format comes from the extension when omitted for `.md`, `.rst` and `.adoc`, and from the name for `openapi.yaml` and its likes.  
Any other extension needs a `format`, and so does a `.txt` file, which is not a format of its own.

```
[site]
title = "Recipes"
base_url = "https://recipes.example.org"

[[nav]]
name = "Guides"
url = "/guides/"
section = "guides"

[[section]]
name = "guides"
sidebar = true

[[page]]
glob = "docs/guides/*.md"
section = "guides"
```

The path of `base_url` prefixes every address of the site, so a site published under a project name works, and `--base-url` replaces it to look at a build elsewhere.

## A site in several languages

<!-- site: alias words="bilingual translation i18n french twin" -->

The key `languages` of `[site]` lists the codes of the languages of the site, the default one first.

```toml
[site]
dir = "docs/site"
languages = ["en", "fr"]
```

A file `NAME.EXT` has a twin `NAME.CODE.EXT` beside it in the language CODE.  
The build of a language reads the twin of each file when it exists, and the file itself otherwise.  
Only a declared code makes a twin, so `v1.2.md` stays a document of its own.

| Text the site shows              | Its twin in French                                                    |
| -------------------------------- | --------------------------------------------------------------------- |
| a document                       | `install.fr.md`, with its title, captions, slides and `scenes` blocks |
| a title of a section or a folder | the twin of the `index.md` of its folder, `index.fr.md`               |
| an image, a figure, a scene file | `fig.fr.svg`, `load.fr.scenes`, when the words differ                 |
| a narration clip or a sound      | `narration/proofing-1-1.fr.mp3`                                       |
| a table or a session of a widget | `rules.fr.tsv`, `run.fr.cast`                                         |
| an included properties file      | `components/bread.fr.toml`, which replaces `components/bread.toml`    |
| a data file                      | `data/site.fr.toml`, which replaces `data/site.toml`                  |
| a template of the site           | `templates/index.fr.html`, which replaces `templates/index.html`      |

The default language is built at the addresses of a site with 1 language.  
Another language is built below its code, at the same paths: `/bread/starter/` and `/fr/bread/starter/`.  
The assets and the cited files are served once, at the root, and every language shares them.  
The static files of the theme and of the site are copied below each language, with its own search index, `llms.txt` and `widgets.json`.

Every page knows the same page in each language.  
The built-in themes show a switch of languages in their header, and every page gets a `link rel="alternate"` for each language.  
A document without a twin is still built in the other language: its page shows the default language, starts with a line that says it is not translated yet, and the switch marks it.  
The build lists each one as `i18n-missing` and goes on.  
`enable = ["i18n-missing"]` in `[lint]` stops the build instead, for a site whose translation is complete.  
`dkt lint` reports the same documents.

dkt writes the words of its interface in the language of the page: the search box, the slide bar, the player of scenes, the pager and the widgets.  
It holds them in English and in French.  
A language without a table keeps the English words.

A site with no `languages` sees none of this: its pages and its addresses stay as they were, in English.

## Properties in several files

The key `include` of the properties file lists names, such as `parts/bread`.

| For each name | Gives                                         |
| ------------- | --------------------------------------------- |
| `NAME.toml`   | tables that join those of the properties file |

```toml
include = ["parts/bread", "parts/soups"]
```

The order of the list is the order of the tables.  
The tables of a file take the same keys as the properties file, and their paths are read from its folder.  
A list of tables, such as `[[asset]]`, grows with each file.  
Any other key that 2 files give stops the build and names the file.  
An included file does not include another.

## The data folder

The `.toml` files of a folder `data`, beside the properties file, add their keys to `[data]`.

| In `data/NAME.toml` | Read by the templates as |
| ------------------- | ------------------------ |
| `[sites.bread]`     | `data.sites.bread`       |
| `[[components]]`    | `data.components`        |

The files are read in the order of their names.  
A key that 2 files, or a file and `[data]`, both give stops the build and names them.

## The data of a page

The `page` annotation gives a page data with the keys `data-NAME`, and a hyphen in the name makes a table.  
The templates read them in `data`, over the data of `[data]` and of the folder `data`.

| Written on a page                 | Read by the templates as |
| --------------------------------- | ------------------------ |
| `data-repo=https://example.org`   | `data.repo`              |
| `data-brand-favicon=/brand/a.svg` | `data.brand.favicon`     |

The `page` annotation of an `index.md` gives its data to its page and to every page below it.  
A deeper `index.md`, or a page, wins for the keys it gives.  
`[data]` keeps the data that every page shares.

## Linking to a document of another site tree

A document that another repository holds is linked by the address it has there, so that the link works on its own host too.  
`[[mirror]]` tells the site that the files behind such an address are in its own tree.

```
[[mirror]]
url = "https://github.com/org/other/blob/main/"
src = ".src/other"
exclude = ["docs/STATUS.md"]
```

A link that starts with `url` is looked up under `src`, unless `exclude` names the file: the link stays as written and the check leaves it alone.
 The check refuses it as `link-unserved` when
the site serves no page or asset for that file, and the build writes the link to the page.

The body of a page starts with its title and its first paragraph, as the document does on GitHub, so a template does not write them again.

## Leaving files out of an asset directory

An asset directory is copied as it is, so a draft or a file of work in it would be published.  
`exclude` lists the patterns of what to leave out, written like the lines of a `.gitignore` file.

| Pattern     | Leaves out                                                                     |
| ----------- | ------------------------------------------------------------------------------ |
| `*.dot`     | the files and directories of that name, at any depth                           |
| `draft/`    | the directories of that name, at any depth, and what they hold                 |
| `raw/*.png` | the paths from the root of the asset directory, when the pattern holds a slash |
| `**/old-*`  | the same, with `**` for any number of directories, none included               |

`*` stands for any run of characters and `?` for 1 character, neither of them a slash.  
A link to a file that an asset directory leaves out is refused by the check as `link-unserved`.

```
[[asset]]
src = "docs/img"
url = "/img"
exclude = ["*.psd", "draft/"]
```
