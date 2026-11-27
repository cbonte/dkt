# confluence

Writes the pages of a site to Confluence.

```
dkt confluence check dkt.toml
dkt confluence plan dkt.toml
dkt confluence push dkt.toml
dkt confluence export dkt.toml -o confluence
```

| Command  | Effect                                               |
| -------- | ---------------------------------------------------- |
| `check`  | tells who pushes, to which space, under which page   |
| `plan`   | prints what a push would change and writes nothing   |
| `push`   | writes the pages, their attachments and their order  |
| `export` | writes the pages to a directory and makes no request |

## Settings

The `[confluence]` table of the properties file says where the pages go.

| Key      | Meaning                                                         |
| -------- | --------------------------------------------------------------- |
| `url`    | the address of Confluence, with its context path                |
| `space`  | the key of the space                                            |
| `parent` | the identifier of the page or the folder the pages go under     |
| `kind`   | `cloud`, or `datacenter` for Confluence Data Center             |
| `labels` | the labels of every page                                        |
| `toc`    | `true` puts a table of contents at the top of a page            |
| `source` | the address of the source of a page, with `{path}` for its file |
| `width`  | `full` or `fixed`, the width of every page on Confluence Cloud  |

Without `parent`, the pages of the site go to the root of the space.  
The order of the pages at the root of a space is not set.

The parent is a page, or a folder on Confluence Cloud.  
The folder must exist, and dkt does not create it.  
dkt reads the type of the parent from its identifier.  
A page whose parent is the folder is created and updated with the REST API v2.  
Confluence Data Center has no folder.  
A parent of another type stops `check`, `plan` and `push`.

```
[confluence]
url = "https://example.atlassian.net/wiki"
space = "DOC"
parent = "123456"
```

### Labels

A page takes the labels of `labels`, and those of the key `labels` of its `page` annotation.  
The names are separated by spaces.  
A label is written in lower case.

```
[confluence]
labels = ["recipes", "doc"]
```

```
<!-- site: page labels="pastry baking" -->
```

Every command stops on a label with a space or a character that Confluence refuses: `:`, `;`, `,`, `.`, `?`, `&`, `[`, `]`, `(`, `)`, `#`, `^`, `*`, `@`, `!`, `<`, `>`.  
A section takes the labels of `labels` only.

### Width

A page takes the width of the key `width` of its `page` annotation, else the one of `width`.  
The value is `full` or `fixed`.  
Any other value stops every command.

```
[confluence]
width = "full"
```

```
<!-- site: page width="fixed" -->
```

| Width   | Value of both properties |
| ------- | ------------------------ |
| `full`  | `full-width`             |
| `fixed` | `fixed-width`            |

Confluence Cloud holds the width of a page in 2 content properties, `content-appearance-published` and `content-appearance-draft`.  
`plan` and `push` read them with the pages.  
A page keeps its width when both properties hold the value of its width.  
A page without a width keeps the width it has in the space.  
Confluence Data Center ignores the width and writes nothing.  
A section takes the width of its index document, else the one of `width`.

| Request                                 | Use                                       |
| --------------------------------------- | ----------------------------------------- |
| `POST /rest/api/content/ID/property`    | add a property that the page lacks        |
| `PUT /rest/api/content/ID/property/KEY` | replace a property, at its version plus 1 |

### Tables

dkt gives each column of a table a width in px, from the text of its cells.  
The source needs no directive.

| Width of the page    | Room of the table |
| -------------------- | ----------------- |
| `full`               | 1800 px           |
| `fixed`, or no width | 760 px            |

The widths follow the automatic table layout of CSS 2.1.

| Bound of a column | Text measured             |
| ----------------- | ------------------------- |
| narrowest         | its widest word           |
| widest            | its widest cell on 1 line |

When every column fits the room at its widest, each column takes its widest.  
Else each column takes its narrowest.  
The room left then goes to the columns in proportion to the difference between their widest and their narrowest.  
A table that does not fit at its narrowest keeps its narrowest widths.  
The widths are then scaled by 1 factor, so that the table fills the room.  
The first column takes the px left by the rounding, as the Confluence Cloud editor does.

The text is measured at 16 px, the size of the text of a page in the Atlassian editor.  
A header cell is measured in bold.  
A column adds the padding and the border of a cell to its text.  
A column is never narrower than 48 px.  
A short column, such as a column of identifiers, stays narrow.  
The text columns take the room left.

The table carries `data-layout="center"`, as the Confluence Cloud editor writes it.  
Its `data-table-width` is the room.  
Each column is a `col` of a `colgroup`, with its width in px.

Confluence Data Center gets its tables without widths.  
A change of the widths changes the hash of the page.  
`push` then sends the page again.

### Top of a page

| Order | Block                      | When                                                     |
| ----- | -------------------------- | -------------------------------------------------------- |
| 1     | a `note` macro, the banner | `source` or `banner` is set                              |
| 2     | a `toc` macro              | `toc = true` and the page has 2 headings below its title |

The banner says that the page comes from a file and that the file is the one to change.  
Its sentence is in the language of the site, the first one of `languages`.  
dkt has the sentence in English and in French, and writes it in English for another language.  
`{path}` is the path of the file from the folder of the properties file, linked to `source` where `{path}` is replaced by that path.  
`source` without `{path}` stops the command.  
A page read from an address has no banner.

```
[confluence]
toc = true
source = "https://example.org/repo/-/blob/main/{path}"
```

```
Page générée depuis docs/guide.md. Modifier la source, pas cette page.
```

`banner` replaces that sentence with Markdown of its own, and `banner_title` gives the note a title.  
Both take marks, replaced for each page.

| Mark          | Replaced by                                                  |
| ------------- | ------------------------------------------------------------ |
| `{url}`       | the address of the source, from `source`                     |
| `{path}`      | the path of the file from the folder of the properties file  |
| `{title}`     | the title of the page in Confluence                          |
| `{site}`      | the title of the site                                        |
| `{data.NAME}` | the key `NAME` of the [data of the page](../03-site/01-properties.md#the-data-of-a-page) |

A dot in `NAME` goes down into a table, as `{data.team.name}`.  
A mark that is not in the table stops the command, and so does a `data` key that the page lacks.  
`{url}` without `source` stops the command too.  
Braces around anything else than a name stay as they are.

```
[confluence]
source = "https://example.org/repo/-/blob/main/{path}"
banner_title = "Generated from the repository {data.repo}"
banner = "Do not edit in Confluence. Fix the repository instead: [Source]({url})"
```

A heading counts when it is not the first heading of the page at level 1, which is the title.  
A section has no banner and no table of contents.

### Titles

The title of a page in a space is unique.  
The first heading of level 1 of a document is the title of its page, and the body leaves it out.  
The table `[confluence.titles]` gives a page a title of its own in Confluence, and the site keeps its title.  
A key is the path of the document, or `section:NAME` for a section.

```
[confluence.titles]
"docs/site/02-formats/06-several.md" = "Formats together"
"section:formats" = "Formats"
```

## Credentials

The commands read the credentials from the first source that has them.

| Order | Source                  | Holds                                   |
| ----- | ----------------------- | --------------------------------------- |
| 1     | `--token-file FILE`     | the token, on its first line            |
| 2     | `DKT_CONFLUENCE_TOKEN`  | the token                               |
| 3     | `~/.netrc`, or `$NETRC` | the account and the token of the host   |
| 4     | a prompt                | what is missing, the token without echo |

`DKT_CONFLUENCE_USER` holds the account.  
Confluence Cloud needs an account and an API token.  
Confluence Data Center needs a personal access token.  
The prompt appears only on a Unix terminal.

A secret is never written to a file and never printed.  
An error message shows the secret as `***`.

## Connection

| Rule              | Effect                                                  |
| ----------------- | ------------------------------------------------------- |
| address           | `https`, or `http` on the machine itself                |
| proxy             | read from the environment                               |
| redirect          | followed, with the credentials kept on the same host    |
| answer 429 or 503 | the request waits for the time given and is sent again  |
| cut read          | a read that the connection cuts waits and is sent again |
| cut write         | a write that the connection cuts stops the run          |
| failed deletion   | a deletion that fails with 500 or more is sent again    |
| requests          | kept apart by a short delay                             |

## Check

`check` reads the account, the space and the parent.  
A folder takes 1 more read, for the identifier of its space.  
It stops when the account may not create pages in the space.

```
account  Me (acc-1)
space    DOC Documentation
create   yes
parent   123456 "Home"
```

A parent folder ends its line with `(folder)`.

```
parent   3657662503 "2026" (folder)
```

## Push

`plan` and `push` compare the pages of the site with the pages of the space.

| Line                          | Meaning                                                                         |
| ----------------------------- | ------------------------------------------------------------------------------- |
| `create`                      | the page does not exist                                                         |
| `update`                      | the body, the parent, an attachment, the width or the labels changed            |
| `update    interrupted push`  | the last push of the page did not end                                           |
| `adopt`                       | an existing page becomes the page of the site                                   |
| `conflict`                    | the page cannot be written                                                      |
| `unchanged`                   | nothing to write                                                                |
| `orphan`                      | a page the site no longer holds                                                 |
| `folder` after the first word | the line is about a [folder](#folders)                                          |

A line that sends attachments names them in brackets after `attachments`.  
An attachment that `push` deletes follows them with a `-`.  
A line that changes labels ends with them in brackets, `+` for a label added and `-` for a label removed.  
An `adopt` line names `parent` when the page goes under another parent.  
An `update` line names `width` when the width changes.  
`create`, `adopt` and `update    interrupted push` write the whole page, and do not name the width.

```
create    attachments [shot.png] [+guide]  Start (page:docs/start.md)
update    body, attachments [diagram-5d41402abc4b.svg -diagram-7d793037a076.svg]  Pies (page:docs/pies.md)
update    attachments [shot.png]  Start (page:docs/start.md)
update    interrupted push, attachments [diagram-5d41402abc4b.svg]  Pies (page:docs/pies.md)
adopt     attachments [map.png]  Map (page:docs/map.md)
adopt     parent  Pies (page:docs/pies.md)
update    labels [+pastry -baking]  Pies (page:docs/pies.md)
update    width  Start (page:docs/start.md)
update    body, width  Pies (page:docs/pies.md)
```

A section is a page that lists its children.  
A page is written under the page above it in the [tree of its section](../03-site/01-properties.md#the-tree-of-a-section).  
A top page of a section is written under the page of its section.  
The page of a subfolder is the body of its `index.md`, with no list of its children.  
A subfolder whose `index.md` is a [folder](#folders) is a folder of Confluence Cloud.  
Siblings follow their `weight`, then their title.  
On Confluence Cloud, `push` reads the siblings with the REST API v2, folders included.  
A page or a folder that the site does not write keeps its place among them.  
The sections come before the top pages, in the order of the site: the order of their folders, or of their `[[section]]` tables.

`push` writes the pages, the attachments that changed, the labels, the width and the order of the siblings.  
It writes nothing for a page that is unchanged.  
A change of labels alone writes the labels and keeps the version of the page.  
A change of attachments alone writes the attachments and keeps the version of the page.  
A change of width alone writes the 2 properties of the width and keeps the version of the page.  
The width is written after the page.  
An attachment that a page no longer shows stays on the page.

### Folders

A [folder](../03-site/01-properties.md#folders) of the site is a folder of Confluence Cloud.  
It has no body, no attachment, no width and no label.

| Line               | Meaning                                                                    |
| ------------------ | -------------------------------------------------------------------------- |
| `create    folder` | no folder of its title lies under its parent                               |
| `adopt     folder` | a folder of its title under its parent becomes the folder of the site      |
| `unchanged folder` | the folder of its title under its parent is already the folder of the site |

```
create    folder  Poc & Design (section:poc-design)
adopt     folder  2026 (page:site/poc-design/2026/index.md)
unchanged folder  2026 (page:site/poc-design/2026/index.md)
orphan    folder  2025 (98765)
```

`plan` and `push` find a folder at each run by its title, among the contents under the page or the folder of its parent.  
A folder needs no `--adopt`.  
A folder carries the property `dkt`, as a page does.  
The property tells the folder of the site from a folder that a person made.  
The pages below a folder are created and updated with the REST API v2.  
A folder at the root of the space stops `plan` and `push`.  
The REST API v2 lists no folder at the root of a space, so the settings need a `parent`.  
`--orphans` acts on pages only.  
A folder that carries the property of the site and that no folder of the site takes is an orphan.  
`plan` and `push` report it on an `orphan    folder` line, and never change it.  
They look for it under the parent of the settings and under each page and folder of the site, not elsewhere in the space.

| Request                                         | Use                                              |
| ----------------------------------------------- | ------------------------------------------------ |
| `GET /api/v2/pages/ID/direct-children`          | list the contents under a page                   |
| `GET /api/v2/folders/ID/direct-children`        | list the contents under a folder                 |
| `POST /api/v2/folders`                          | create a folder                                  |
| `GET /api/v2/folders/ID/properties?key=dkt`     | read the property of a folder                    |
| `POST /api/v2/folders/ID/properties`            | add the property to a folder                     |
| `PUT /api/v2/folders/ID/properties/PROPERTY`    | replace the property, at its version plus 1      |
| `PUT /rest/api/content/ID/move/POSITION/TARGET` | put a page or a folder before or after a sibling |

`PROPERTY` is the identifier of the property that the read gives.  
Confluence Data Center has no folders.  
There a folder is a page with no body, with the labels, the lines, the property and the order of a page.

### Attachments

dkt writes the SHA-256 of the file in the comment of each attachment it sends.

```
dkt sha256:d013614dc14a37ee20fe92005737ab7d3427e7e93580ad56ef8a42205e7f7a4e
```

`plan` and `push` list the attachments of each page of the space that a page of the site with attachments may write.  
The comment is read from `metadata.comment`, or from `version.message` when the first is empty.  
An attachment is sent in 2 cases:

- the page has no attachment of its name
- the comment of the attachment does not hold the hash of the file

A comment that does not start with `dkt sha256:` counts as different.  
An attachment that a person or an older dkt added is then sent again.

| Request                                                  | Where       | Use                                    |
| -------------------------------------------------------- | ----------- | -------------------------------------- |
| `GET /rest/api/content/ID/child/attachment`              | both        | list the attachments                   |
| `PUT /rest/api/content/ID/child/attachment`              | Cloud       | add or replace the attachment by name  |
| `POST /rest/api/content/ID/child/attachment`             | Data Center | add an attachment                      |
| `POST /rest/api/content/ID/child/attachment/ATTACH/data` | Data Center | replace the data of `ATTACH`           |
| `DELETE /rest/api/content/ATTACH`                        | both        | move `ATTACH` to the trash             |

`ATTACH` is the identifier that the listing gives.  
A write sends the header `X-Atlassian-Token: no-check` and the fields `file`, `comment` and `minorEdit` set to `true`.  
`push` sends the attachments of a page before its property.  
It deletes the old ones once the body no longer shows them.

### Ownership

`plan` and `push` find each page of the site by its title in the space.  
The name and the folder of its file only set its order and its place in the tree.  
A file renamed or renumbered keeps its page.  
A page whose title changes is a new page, and the page of its old title is an orphan.  
`--adopt-id` keeps the page of the old title under the new one.

Each page that `push` writes carries a property `dkt`.  
The property holds the site, the source of the page, its hash and the version that the push wrote.  
It also holds the labels that dkt added.  
`push` never changes a page without it, unless it is adopted.  
The hash of each attachment is in the comment of the attachment.  
`push` deletes an attachment with this comment when the page no longer uses it.  
An attachment without it stays.

`push` removes a label only when dkt added it and the site no longer asks for it.  
A label that a person added first stays, even when the site asks for it then stops.

### Conflicts

| Case                                       | Result                                |
| ------------------------------------------ | ------------------------------------- |
| a person edited a page since the last push | the page is skipped and the run fails |
| a page of the space has the title          | the page is skipped and the run fails |
| the parent of a page was not written       | the page is skipped and the run fails |

The other pages are written.  
`--overwrite` writes the pages that a person edited.

### Interrupted run

A run that stopped is resumed by running it again.  
A page that the run made and did not mark is taken back when nobody edited it and the same account made it.  
A page whose last write did not end is written again.  
Its attachments are compared with the files of the site, and each one that differs is sent.

### Options

| Option               | Effect                                                     |
| -------------------- | ---------------------------------------------------------- |
| `--overwrite`        | write the pages that a person edited                       |
| `--adopt`            | take the pages of the space that have the title of a page  |
| `--adopt-id ID=PAGE` | take the page `ID` for the page `PAGE` of the site         |
| `--orphans MODE`     | `report`, `archive` or `delete`                            |
| `--only PAGE`        | write this page and the pages above it                     |
| `--render NAME`      | keep the conditions that `[render.NAME]` admits, as is     |

`--orphans` acts on the pages that carry the property only.  
`delete` moves a page to the trash.  
`archive` needs Confluence Cloud.  
`--only` takes a path or `section:NAME`, and can be given several times.  
The path of the `index.md` of a section names that section.

## Export

`export` reads the site as `dkt site` does and writes the pages to a directory.  
It makes no request.

| Path            | Holds                                                                   |
| --------------- | ----------------------------------------------------------------------- |
| `manifest.json` | the pages and the folders, their parents, their labels and their hashes |
| `pages/`        | the storage format of each page                                         |
| `attachments/`  | the images and the diagrams of each page                                |

`dkt confluence export` clears the directory first, if it made it.

| In the site                                    | In Confluence                        |
| ---------------------------------------------- | ------------------------------------ |
| a section                                      | a page with a list of its children   |
| a folder, or a section whose `index.md` is one | a folder                             |
| a top page of a section                        | a child of the page of the section   |
| a page below another page                      | a child of that page                 |
| a page outside any section                     | a page under the root                |
| a link to another document                     | a link to its page                   |
| a link to a section, `#a` or `b.md#a`          | a link to the text of its heading    |
| a link to a file the site lacks                | its text, and a warning              |
| an image of a file                             | an attachment of the page            |
| a diagram that dkt draws                       | an SVG attachment, shown as an image |
| a hidden page                                  | no page                              |
| an alert `NOTE` or `IMPORTANT`                 | an `info` macro, blue                |
| an alert `TIP`                                 | a `tip` macro, green                 |
| an alert `WARNING`                             | a `note` macro, yellow               |
| an alert `CAUTION`                             | a `warning` macro, red               |
| a `fold` widget                                | an `expand` macro with its title     |
| another widget                                 | the blocks it holds                  |
| a conditional block, admitted                  | its content, written as is           |
| a page with conditions, admitted               | its content, written as is           |
| a condition without `--render`                 | nothing                              |

A first line of an alert wholly in bold is the `title` of its macro, and leaves its body.  
An alert without such a line has a macro without title.

The title of a page is unique in a space.  
`export` stops when 2 pages have the same title, and `[confluence.titles]` sets the one to change.

Each page has a `hash` in the manifest.  
It changes when the body, an attachment or a label changes.  
A folder has `folder` set to `true`, its `title`, its `parent` and its `weight`, and no `body_file` and no `hash`.

### Diagrams

A `mermaid`, `dot`, `graphviz` or `gv` block that dkt draws becomes an SVG attachment of the page.  
The SVG is the file that [`dkt convert --to svg`](03-convert.md#svg) writes.  
The attachment is named `diagram-HASH.svg`.  
`HASH` is the start of the SHA-256 of the language and the text of the block, in 12 hexadecimal digits.  
The name depends neither on the name of the document nor on the place of the block.  
A diagram added among others sends only its own attachment.  
2 identical blocks of a page share 1 attachment.  
A block that dkt does not draw stays a `code` macro of its source.  
Every command stops when an image of the page has the name of a diagram.  
A changed diagram gets a new name, and `push` sends it as a new attachment.

Every command takes `--render NAME`, as [Conditions](../03-site/09-conditions.md#confluence) tells.  
Without it, a conditional block or page is not published.  
`check` stops when the render is not declared.

The conversion of a page is described in [convert](03-convert.md#confluence).
