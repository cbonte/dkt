# Versions of a documentation

Serves several versions of a documentation under 1 address, with a selector of versions in every page.

```
dkt site dkt.toml -o public --docs-version 1.1 --source doc=../1.1   # build the version 1.1 into public/1.1
dkt site dkt.toml -o public --only versions                          # refresh the root from the declared list
```

All the versions are built from one properties file.
The sources of a version are a tree that `--source` points at, such as a checkout of its branch.
A version is kept as it was built, so a new build of 1 version leaves the others alone.
The directory `examples/versions` of the repository holds a sample of 2 versions to build this way.

## The tree

```
public/
  index.html       leads to the latest version and lists every version
  versions.json    the declared list, read by the selector in the browser
  latest/          redirect pages to the same page in the latest version
  1.1/             a version, with its own pages, index and files
  1.0/
  2.0/
```

A version is an ordinary site whose base address ends with its name.
With `base_url = "https://example.com/docs"`, the version 1.1 is served at `https://example.com/docs/1.1/`.
Its links, its search and its widgets stay inside that address.

## Declaring the versions

The versions are declared in the properties file, newest first.

```
[site]
versions = ["2.0", "1.1", "1.0"]
latest = "1.1"
```

| Key        | Meaning                                                                              |
| ---------- | ------------------------------------------------------------------------------------ |
| `versions` | the names of the versions, each the directory of the version and its address segment |
| `latest`   | the name of the latest version, the first one listed when omitted                    |

dkt does not compare version names, so `2026.10` or `v3` need no rule.

## What the site says of a version

dkt knows a name, an address and which version is the latest.
A title, a status or a warning is data of the site, written in `[data.versions]` under the name of the version.

```
[data.versions]
"2.0" = { title = "2.0-dev", status = "dev", note = "A development version that is not released." }
"1.0" = { status = "deprecated", note = "A deprecated version." }
```

| Key      | Shown by the built-in themes                                     |
| -------- | ---------------------------------------------------------------- |
| `title`  | the label of the version in the selector, the name when omitted  |
| `status` | a word after the label, in parentheses                           |
| `note`   | the warning above the content, with a link to the latest version |

The latest version is marked `(latest)` in place of its status.  
Any other key is kept, and a template reads it as `v.data.KEY` in the list `versions` and as `site.version.data.KEY`.  
`versions.json` holds the same `data` for each version, so the selector reads it in the browser.

A name is made of letters, digits, `.`, `_` and `-`, and does not start with `.`.
The names `latest`, `index.html` and `versions.json` belong to the root and are refused.

## Building a version

`--docs-version NAME` builds the version NAME into the directory `NAME` of the output directory.
Its base address is the base address of the site followed by `/NAME`, and `--base-url` sets the base of the root.
The build leaves the other versions and the files of the root as they are.

The build reads the versions of the properties, with their data, for the selector and for the warning of its version.
Each page thus has its title, its status and its note.

The build never reads `versions.json`.
A properties file that declares versions without the one being built stops the build.
The script of the versions completes the selector in the browser from `versions.json`.

A version is built whole, so `--only` does not go with `--docs-version`.
A version cannot be built into the directory of a site without versions, and a site without versions cannot be built over a root of versions.

## Refreshing the root

`--only versions` reads the versions of the properties and writes the root, and nothing else.
With a `[home]`, it also builds the home page and the files of the theme and of the site, and no page.

| File            | Content                                                                                                                                              |
| --------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| `versions.json` | each version with its `name`, `url` and `data`, the `latest` version and a `format` number                                                           |
| `index.html`    | the home page of the site when its properties have a `[home]`, otherwise a refresh to the latest version and the list of the versions as plain links |
| `latest/`       | 1 redirect page per page of the latest version, which keeps the anchor                                                                               |

The refresh stops before it writes anything in 2 cases.

- A declared version has no directory, or a directory that no version build made.
- A directory holds a version that the properties do not declare, so a forgotten draft is not published.

The root files are derived again on each refresh, in the order of the declaration.
2 refreshes give the same bytes, whatever order the versions were built in.
Each file is written next to its place, then renamed over the old one.

A newer format of `versions.json` adds fields and never renames one, so the selector of an old version still reads it.

## The selector

The built-in themes show the selector in the header, after the menu, and the warning above the content.
The selector is a disclosure whose links lead to the same page in each version.
A version whose directory does not hold that page gets a link to its home.

| Property           | How                                                                                         |
| ------------------ | ------------------------------------------------------------------------------------------- |
| keyboard           | the summary takes the focus, Enter and Space open it, Tab walks the links, Escape closes it |
| current version    | the label of the summary and `aria-current` on its link                                     |
| state              | written as text in the label, never as a colour alone                                       |
| without JavaScript | the links work, for the versions known when the page was built                              |

The script of the versions reads `versions.json` when the page opens.
It adds the versions built after the page, and shows the `note` that the site wrote for the version.
A page thus learns of a note, a title or a status written after it was built.

A choice in the selector leads to the same page and the same anchor in the target version.
The script reads the pages of the target and their anchors from `version.json` in its directory.

| The target has              | The reader lands on                 |
| --------------------------- | ----------------------------------- |
| the page and the anchor     | the same page at the same anchor    |
| the page and not the anchor | the same page, with a note          |
| not the page                | the home of the target, with a note |

The note names the heading that the target lacks, and closes with its button or with Escape.
It travels to the next page in the storage of the browser tab, so the address stays clean.

## Templates

A version gives its templates 2 more values.

| Name           | Value                                                                        |
| -------------- | ---------------------------------------------------------------------------- |
| `site.version` | `name`, `data`, `latest` and `root` the address of the root                  |
| `versions`     | 1 entry per version, each with `name`, `data`, `url`, `current` and `latest` |

`site.version` is undefined in a site without versions and on the home page of the root, so a template tests it before it reads a field.
The home page of the root gets `versions` with no `current`, and does not redirect: the site decides what it shows.  
The root holds no page, so its menu keeps the entries that lead to the root or out of the site, and leaves out the ones that lead to pages.
`versions` is empty there.
A site without versions is built as it was, byte for byte.

Each built-in theme has `partials/versions.html` for the selector and `partials/version-note.html` for the warning.
A site that writes its own `base.html` can include them.

A theme of its own gets the files of the versions added to each page of a version, as the widgets are.
It gets the meta that names `versions.json`, `versions.css` and `versions.js`.
The script inserts the warning at the start of `main`.
The selector stays the choice of the theme, through `versions`.

## Updating a version from CI

The built tree is kept between runs, such as on a branch served by GitHub Pages.
A run builds the version that changed, refreshes the root, and commits what changed.

```
dkt site dkt.toml -o tree --docs-version 1.1 --source doc=../checkout-1.1
dkt site dkt.toml -o tree --only versions
git add tree/1.1 tree/versions.json tree/index.html tree/latest
git diff --cached --quiet || git commit -m "docs: build 1.1"
```

The marker `.dkt-site` of a version directory is its manifest.
It names the dkt that built the version, the version, and every file the build wrote.

| Case                                                     | What the next build of the version does            |
| -------------------------------------------------------- | -------------------------------------------------- |
| a file the manifest lists and the build no longer writes | removes it                                         |
| a file the manifest does not list, such as `CNAME`       | keeps it as it is                                  |
| a file the manifest does not list and the build writes   | replaces it, with a warning                        |
| a version built by another dkt                           | builds it, with a warning that names both versions |
| an empty marker of an earlier dkt                        | takes every file as written by dkt                 |

A version is written into the hidden sibling `.NAME.dkt-new`, then put in place of `NAME`.
A build that fails leaves the version directory as it was.
A sibling left by a run that was killed is removed by the next build of that version.

The same sources, the same dkt and the same options give the same bytes.
A run whose build changed nothing leaves nothing to commit.
The CI should pin the dkt that builds a version, since a newer dkt changes the look of a version.

## Search

Each version has its own index, so the palette of 1.0 finds the titles of 1.0 only.
The selector leads to the same page in another version.

## An example with HAProxy

Each version of the documentation of HAProxy has its own directory of sources, filled from its release tag.
One properties file names the documents in a source and lists the versions.

```
[[source]]
name = "haproxy"
path = "doc"

[[page]]
src = "haproxy:configuration.txt"
format = "haproxy"
url = "/configuration/"
title = "Configuration Manual"
```

```
dkt site dkt.toml -o public --docs-version 3.4 --source haproxy=src/3.4/doc
dkt site dkt.toml -o public --docs-version 3.2 --source haproxy=src/3.2/doc
dkt site dkt.toml -o public --only versions
```

A reader of `/3.4/configuration/#timeout-client` who picks 3.2 lands on the same keyword in 3.2, when 3.2 has it.
