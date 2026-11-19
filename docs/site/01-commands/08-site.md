# site

Builds a static site from Markdown documents that stay as GitHub shows them, and a properties file.  
The [Site](../03-site/01-properties.md) section describes the properties file, the themes, the colours, the search, the freshness of the pages and the files for agents.  
The pages, the sections and the menu come from the tables of the properties file, or from a folder with [`dir`](../03-site/01-properties.md#a-folder-as-a-section).

```
dkt site                                  # reads dkt.toml, writes public/
dkt site docs/dkt.toml -o out            # another file, another directory
dkt site --base-url http://localhost:8000/preview
dkt site --no-lint                        # skip the check that runs first
dkt site --only section:3.4 --only home   # build a part of the site
dkt site --docs-version 1.1               # build a version of the documentation into public/1.1
dkt site --render ui                      # keep the conditions that [render.ui] admits
```

The paths of the properties file are read from the directory that holds it.  
The output directory, which `--output` (`-o`) names, is cleared before each build, but only when `dkt site` made it, which a `.dkt-site` file inside tells.  
Any other directory that is not empty is left alone, and the build stops.

`--render NAME` keeps the [conditions](../03-site/09-conditions.md) that the table `[render.NAME]` admits.  
Without it, only what has no condition is built.

The documents are read and rendered on several threads, as many as the cores up to 8.  
The variable `DKT_JOBS` sets the number, and `DKT_JOBS=1` builds on one thread with the least memory.

## Building a part of a site

`--only` builds a part of the site and leaves the rest of the output directory as it is.  
It can be given several times.

| Value          | What is built                                                                                 |
| -------------- | --------------------------------------------------------------------------------------------- |
| `home`         | the home page                                                                                 |
| `section:NAME` | the pages of a section and the index of the section                                           |
| `page:SRC`     | one page, by the `src` of its properties                                                      |
| `static`       | the files of the theme, of the site and of the assets                                         |
| `versions`     | the root of the [versions of a documentation](../05-publish/01-versions.md), and nothing else |

The documents out of the scope are not built, so a build can run where only the documents that changed are present.  
The files that the built pages cite are written with them.  
A document out of the scope that is there is read for its [conditions](../03-site/09-conditions.md), so a link to it carries them.  
The check runs over the documents that are built, and a link to a page that is not built goes to the address the properties give it.  
The search index keeps its entries for the pages that are not built and replaces the others, and so does the file of the widgets.

A template that lists the pages of a section shows none for a section that is not built.

```
dkt site --only section:3.4 --only home -o public
```

## The check

<!-- site: alias words="no-lint skip lint" -->

Before anything is written, the documents are checked as `dkt lint` does, with its default rules and the changes of `[lint]`.  
A finding stops the build and is printed as `file:line:column: rule: message`.  
A page hidden by a `page` annotation is not served, not listed and not linked to.

## Trees of sources

A site can take its documents from trees that live elsewhere, such as the submodules of a release or a clone for each version.
The properties file declares each tree once and names a path of it as `NAME:path`:

```toml
[[source]]
name = "soups"
path = ".src/soups"

[[page]]
src = "soups:docs/start/leek.md"
url = "/soups/leek/"
```

`NAME:path` is read in the keys `src`, `glob` and `pages`.
A name has 2 characters or more of `a-z`, `0-9`, `-` and `_`, and begins with a letter.
A text that is not a path, such as a title, is never changed.

Where a tree lies is set in the declaration, and a person can set it elsewhere without touching the file:

| Where                      | Used by                                                                |
| -------------------------- | ---------------------------------------------------------------------- |
| `path` of the `[[source]]` | everyone, the tree that the site is published from                     |
| `dkt.local.toml`           | one machine: the same `[[source]]` tables, kept out of version control |
| `--source NAME=PATH`       | one run of `dkt site` or `dkt serve`, over the other 2                 |

A path is read from the folder of the properties file.
`dkt.local.toml` can only move a tree that the properties file declares.
It may also give the `url` of `[narration]`, for the speech server of one machine, as [narration](10-narration.md) tells.
`dkt serve` watches the trees where they lie, so that a change in a working tree builds the site again.

```sh
dkt serve --source soups=../soups
```
