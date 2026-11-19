# Roadmap

## 0.3.0 Site groups, vector diagrams, data files, versions and replayed sessions

| Area     | Work                                                                                                                                                                                                                 | Priority | State |
| -------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------- | ----- |
| `site`   | Split the menu of a section into titled groups, link to a document of another tree with `[[mirror]]`, leave files out of an asset directory with patterns, and refuse a link to a file that the site does not serve. | 1        | Done  |
| `site`   | Load the widgets and their style in the pages of any theme, and keep the widgets file of a partial build.                                                                                                            | 1        | Done  |
| widgets  | Allow steps and checklist inside tabs, read a table with `table src` and a session with `replay src` from a file.                                                                                                    | 1        | Done  |
| `html`   | Draw Mermaid diagrams as vector figures that fit the column, tinted by role with custom properties a theme may set.                                                                                                  | 1        | Done  |
| `cat`    | Draw Mermaid diagrams with fewer crossings, joined edges and colours by role.                                                                                                                                        | 1        | Done  |
| `replay` | Play a full screen session as a series of SVG snapshots, 1 per step.                                                                                                                                                 | 1        | Done  |
| widgets  | Light the parts of a figure step by step, the steps of a page playing a scene on it.                                                                                                                                 | 1        | Done  |
| `site`   | Serve several versions of the documentation, with a selector of versions.                                                                                                                                            | 1        | Done  |
| `site`   | Build a table from a JSON or a YAML file with `table src`.                                                                                                                                                           | 1        | Done  |

## 0.4.0 More diagrams and formats, Confluence, preview, agents and checks

| Area         | Work                                                                                                                                           | Priority | State |
| ------------ | ---------------------------------------------------------------------------------------------------------------------------------------------- | -------- | ----- |
| `html`       | Draw a Graphviz DOT graph as a diagram, with the layered layout of the Mermaid drawer.                                                         | 1        | Done  |
| formats      | Read an OpenAPI description as a reference page.                                                                                               | 1        | Done  |
| formats      | Read an AsciiDoc document.                                                                                                                     | 1        | Done  |
| `convert`    | Write a manual page, in roff, from a document.                                                                                                 | 2        | Done  |
| `replay`     | Play a full screen session through a terminal emulator in the browser.                                                                         | 3        | Done  |
| `confluence` | Render pages as storage format: blocks, inlines, links, anchors, images and attachments.                                                       | 1        | Done  |
| `confluence` | Render widgets, Mermaid, `diagram` and `ansi` blocks, with a degraded form where Confluence has no equivalent.                                 | 1        | Done  |
| `confluence` | Write the pages, their attachments and a manifest to a directory, with no network, to check them before a push.                                | 1        | Done  |
| `http`       | Reach a Cloud site over native HTTPS with proxy, redirects, timeouts, rate limits and redaction of secrets.                                    | 1        | Done  |
| `confluence` | Read credentials from the decided sources, prompt without echo, and never write or log a secret.                                               | 1        | Done  |
| `confluence` | Probe a site for its account, space and permissions before the first push.                                                                     | 2        | Done  |
| `confluence` | Print the plan of a push as a diff of created, updated, unchanged and orphan pages, without writing.                                           | 1        | Done  |
| `confluence` | Create the pages of a space under a root page, mark their ownership and upload their attachments.                                              | 1        | Done  |
| `confluence` | Update only the pages, attachments, titles, parents and sibling order that changed.                                                            | 1        | Done  |
| `confluence` | Detect an edit made by a person, skip that page and fail the run, or overwrite on request.                                                     | 1        | Done  |
| `confluence` | Resume after an interrupted run and recover lost responses.                                                                                    | 2        | Done  |
| `confluence` | Report the pages that the site no longer holds, and leave them in place.                                                                       | 2        | Done  |
| `confluence` | Adopt existing pages by title or by ID, with the consent of the author of the push.                                                            | 1        | Done  |
| `confluence` | Archive or delete the pages that the site no longer holds, per the decided policy.                                                             | 1        | Done  |
| `confluence` | Push to Confluence Data Center over REST v1 with personal access tokens.                                                                       | 1        | Done  |
| `confluence` | Push a part of a site with `--only`.                                                                                                           | 2        | Done  |
| `serve`      | Serve a site, build it again when a source changes and reload the open pages.                                                                  | 1        | Done  |
| `site`       | Show the days a page was changed and read, and report the pages that are overdue for a review.                                                 | 1        | Done  |
| `site`       | Report text colours of a site whose contrast is too low for a reader.                                                                          | 2        | Done  |
| `site`       | Take the pages of a section from a folder, as a tree of pages ordered by the numbers in front of the names.                                    | 1        | Done  |
| `site`       | Present a page as slides, cut at its headings and its thematic breaks, with notes and one slide per printed page.                              | 2        | Done  |
| `site`       | Write `llms.txt`, `llms-full.txt` and the Markdown of each page for agents.                                                                    | 1        | Done  |
| `narration`  | Record the narration of slides and scenes through a command or a speech server, keep the supplied files, and report the stale clips.           | 1        | Done  |
| `convert`    | Write a Mermaid or Graphviz diagram, or every diagram of a document, as an SVG file that an `<img>` shows in the colour of text of the reader. | 2        | Done  |
| `site`       | Write a site as fragments, a manifest, a scoped CSS and mountable scripts, for an application to show inside its own layout.                   | 1        | Done  |
| `site`       | Show a block, a page or a section only to the readers a condition names, with renders at build and a reference pruning for hosts.              | 1        | Done  |
| `confluence` | Write the labels of a page, attach the diagrams dkt draws, add a table of contents and a banner that leads to the source.                      | 2        | Done  |
| `html`       | Draw Mermaid gantt charts, break labels at `<br/>`, and read `classDef` as emphasis from the theme.                                            | 2        | Done  |

## 0.5.0 Playground and print

| Area         | Work                                                                                        | Priority | State   |
| ------------ | ------------------------------------------------------------------------------------------- | -------- | ------- |
| `playground` | Run dkt as WebAssembly in a page, so that a reader edits a document and sees its rendering. | 2        | Planned |
| `convert`    | Write a document as Typst source, for print and PDF.                                        | 2        | Planned |

## 0.6.0 Films and PDF through Chrome

| Area   | Work                                                                                                                             | Priority | State   |
| ------ | -------------------------------------------------------------------------------------------------------------------------------- | -------- | ------- |
| `film` | Play a scene of a page in Chrome on a virtual clock, and write its frames and its narration as a video or a GIF with `dkt film`. | 2        | Planned |
| `pdf`  | Write a page or a deck as a PDF through Chrome, with a scene as 1 image for each step, from `dkt pdf`.                           | 2        | Planned |
