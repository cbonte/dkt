# Unreleased

## Added

- toc: show a table of contents where a document writes [[_TOC_]] or [TOC].

## Changed

- confluence: stop on a key that [confluence] does not have.
- site: order the pages of a folder by the links of its index, not by their numbers.
- site: draw no list of pages on a section whose index links them.
- confluence: end a section with its children only when its index does not link them.

## Removed

- confluence: drop the toc key, which the [[_TOC_]] tag replaces.
- confluence: stop writing manifest.json in the export folder.
- site: drop the weight key of the page annotation, which the links of the index replace.
- site: drop the order key of [[page]], which the links of the index replace.

# 0.4.0 - 2026-12-02

## Added

- html: colour the ends of a Mermaid flowchart that has a decision.
- widgets: fold blocks under a title that the reader opens, with fold.
- site: serve the files a page cites without an [[asset]] entry.
- confluence: write the labels of a page and of every page, with labels.
- confluence: attach the diagrams that dkt draws as SVG images.
- confluence: start a page with a table of contents, with toc.
- confluence: start a page with a banner that leads to its source, with source.
- site: show a block, a page or a section to some readers only, with renders.
- prune: write what a host sends a reader from an embed build with conditions.
- html: draw Mermaid gantt charts on a time axis, in pages and in the terminal.
- html: read a Mermaid classDef as emphasis in the colours of the theme.
- site: write a site as fragments and a manifest for an application, with embed.
- narration: record the voice of slides and scenes, and report the stale clips.
- convert: write a diagram or the diagrams of a document as SVG files.
- site: end the address of an audio file with the version of the file.
- slides: fit a phone and move the deck with a swipe or a tap.
- site: build a site in several languages from twin documents, with languages.
- site: stop the build when 2 pages have the same address.
- themes: open the links of the header from a button on a narrow screen.
- site: report the text colours whose contrast is too low.
- site: show the days a page was changed and read, and report the stale ones.
- site: write llms.txt, llms-full.txt and the Markdown of each page, with llms.
- serve: serve a site and build it again when a source changes.
- site: present a page as slides, with notes and one slide per printed page.
- site: keep the data of the templates in the .toml files of a data folder.
- site: split the properties of a site in files, one per component, with include.
- site: make a document the index page of a section, with index.
- site: take the pages and the groups of a section from a folder, with dir.
- site: set the template and data of a page in its annotation or an index.md above.
- widgets: lay a carousel out as tabs and a window, with layout.
- site: read the pattern of a group of pages from a tree of sources.
- site: play animated scenes over an SVG figure, from a scenes block.
- site: play sounds in scenes, from a theme, a cue or an audio file.
- formats: read an AsciiDoc document.
- html: draw a Graphviz DOT graph as a diagram, from a dot block.
- cat: draw a Graphviz DOT graph with box characters.
- site: show the groups of a section in the menu and on the page of the section.
- docker: publish an image of dkt for the CI of a site.
- widgets: frame the panel of a tab, with frame on tabs.
- replay: play a full screen session on a terminal screen, with live.
- rst: read the file of a literalinclude and of a csv-table.
- rst: link a doc role and the entries of a toctree to their documents.
- html: draw a formula as MathML, from a math block and from dollar signs.
- formats: pick a table widget for a long table.
- rst: read the tabs of Sphinx as a tabs widget.
- asciidoc: read the tabs block as a tabs widget.
- formats: read a document from an http or https address.
- formats: read an OpenAPI description as a reference page.
- convert: write a manual page, in roff, from a document.
- convert: write a document in the storage format of Confluence.
- confluence: export a site to a directory, with its attachments and a manifest.
- confluence: check the account, the space and the permissions of a Confluence.
- confluence: push the pages of a site to a space.
- haproxy: answer to the anchors of the HTML manual for a keyword.
- haproxy: open a menu of the chapters on a keyword that several define.
- haproxy: colour the brackets of a syntax and the comments of an example.
- haproxy: draw the labels of arguments and examples.
- openapi: put the examples of a body or of the responses in tabs.
- project: give fmt, toc and lint the defaults of the dkt.toml above a file.
- alerts: title an alert with its bold first line and, on a site, the icon of its kind.

## Changed

- html: draw a self loop as a square edge with the corners of the other edges.
- html: draw every diagram condensed, with lines broken between words.
- site: write the root of the versions as a home page that lists them.
- site: list the versions in site.versions, and their details in data.versions.
- themes: let the text of the docs theme take the width of the page, like its code.
- themes: square every corner of a block or menu entry with a bar on its left.
- site: leave the headings of tabs out of the menu of a page and of the search.
- haproxy: write the sections of a keyword as a table.
- haproxy: keep the words of the labels of a keyword, such as its contexts.
- haproxy: write the places that a keyword is usable in as a table.
- haproxy: put a sign before yes and no in the table of the sections of a keyword.
- html: set a single-edge source of another subgraph beside its target.
- site: make each subfolder of a section a page with its index.md, at any depth.
- site: keep the name of a document in its address, with its numbers and capitals.
- html: draw the edges of a diagram as short as they can be, with fewer bends.

## Fixed

- html: draw a Mermaid label that holds a character reference such as &lt;.
- html: route the edges of a diagram straight and from distinct points.
- html: read the text of a Mermaid link that touches its lines.
- site: stop the build on a key that [site] does not have.
- html: break the labels of every Mermaid diagram at a br tag.
- site: keep the recent pages of the search apart for each site of one host.
- rst: keep the caption and the legend of a figure.
- html: return a back edge of a diagram by the side across the flow.
- html: keep each node of a diagram in its own subgraph and edges off the titles.
- html: keep a long edge of a diagram straight through its label.
- html: centre a node of a diagram between its 2 targets that it alone reaches.
- rst: leave out the content of an only directive for another builder.

## Removed

- site: remove the figures table and the name of a figure, which a src replaces.
- site: remove the groups of a section, which the tree of its folders replaces.

# 0.3.0 - 2026-11-01

## Added

- site: load the widgets and their style in the pages of any theme.
- site: refuse a link to a file that the site does not serve, as link-unserved.
- site: leave files out of an asset directory with patterns, at any depth.
- widgets: allow steps and checklist inside tabs.
- site: split the menu of a section into titled groups with [[section.group]].
- table: build the table from a file of values with src.
- replay: read the session from a recorded file with src.
- table: build the table from a JSON or a YAML file with src.
- replay: play a full screen session as a series of SVG snapshots, 1 per step.
- lint: check the file that a table or a replay names, as the site reads it.
- site: serve a link to a document of another tree by its address, with [[mirror]].
- html: draw Mermaid diagrams as vector figures that fit the column, with subgraphs and blocks.
- html: tint the parts of a diagram by role, with custom properties a theme may set.
- cat: colour the nodes of a diagram by role, its main path and its edge labels.
- cat: colour the parts of a sequence diagram and the bars of a pie chart.
- site: build a version of the documentation beside the others.
- site: list the versions declared with [[version]] and lead the root to the latest.
- site: choose a version from a selector that keeps the page being read.
- site: serve the latest version under a stable address.
- site: remove the files that a new build of a version no longer writes.
- site: warn when a version was built by another dkt.
- site: keep the anchor of the page when the chosen version has it.
- widgets: light the parts of an SVG figure step by step with the scene widget.

## Changed

- haproxy: break the line where the text breaks it after a full stop, a colon or a question mark.
- site: refuse repo and branch in the site table, and read the repository link from data.repo instead.
- cat: draw Mermaid flowcharts with fewer crossings and straight edges between facing nodes.
- cat: join the edges of a diagram that reach one node into a single last line.

## Fixed

- site: keep the widgets file of the pages a partial build does not build.
- site: give the index and the widgets file of a partial build the order of a full build.

# 0.2.0 - 2026-10-31

## Added

- widget: wrap blocks in a widget annotation to make tabs, a checklist, steps or a quiz.
- widget: scroll a carousel like a gallery, with several slides in view, a loop and auto-play.
- widget: enlarge the pictures of a carousel, and load the ones out of view when needed.
- widget: group tabs, so that a choice made in one set is made in the others.
- widget: filter and sort a table, with the filter in the address.
- widget: compare 2 pictures with a slider, and read a diff on 1 side or on 2.
- widget: draw a table as bars or lines, and turn a table into flashcards.
- widget: put numbered pins on a picture, tied to the items of a list.
- widget: write a command from a form, and play a terminal session back.
- widget: show only the versions of a changelog that come after the reader's.
- widget: show what the reader has done in the whole site, page by page.
- widget: document every widget, its options, what it remembers and its fallback.
- lint: report a widget that is unknown, nested or never closed.
- lint: let the tabs of a widget repeat their names.
- html: draw Mermaid blocks as SVG figures, and pie charts as pies.
- html: draw ansi blocks with the colours of a terminal.
- site: show examples of formats, themes, widgets and terminal output.
- site: show a card with the title and the description of a page on a link to it.
- site: end the pages of a section with links to the previous and to the next page.
- theme: add a copy button to the code blocks.
- theme: style the alerts and the footnotes of a document.
- theme: close the gaps between the lines of a drawing made of box characters.
- rst: read tables, definition lists, line blocks, footnotes and substitutions.
- rst: read included files, the entries of a toctree, list tables and csv tables.
- rst: read version notes, topics, rubrics, math, option lists and doctests.
- rst: read named and anonymous references, and the common inline roles.

## Changed

- site: convert each document once and build the pages on several threads.
- lint: read the anchors of a file as a stream, with a fraction of the memory.
- ci: run the checks on a pull request, a tag or a manual start, not on every push.

## Fixed

- fmt: keep the marker of an alert alone on its line.
- rst: read the address of a target, which was cut at its last colon.
- rst: read a directive with a space before its colons.

# 0.1.0 - 2026-10-31

## Added

- cat: show a link to the same document as its text.
- cat: draw Mermaid flowcharts as text.
- cat: draw Mermaid rounded and diamond nodes and multi-line labels.
- cat: draw Mermaid edge labels and dotted and thick edges.
- cat: draw Mermaid sequence diagrams as text.
- cat: show Mermaid blocks as code on request.
- cat: draw Mermaid pie charts as bars.
- cat: draw Mermaid state diagrams as text.
- cat: draw Mermaid class diagrams as text.
- cat: draw Mermaid entity-relationship diagrams as text.
- cat: stack a Mermaid flowchart top-down when left-to-right is too wide.
- cat: draw a rule between table rows, or a blank line with --table-rules never.
- cat: render a Markdown file as styled text on the terminal.
- cat: render several files in order with a file name header on each.
- cat: join the lines of a paragraph by default and keep them on request.
- cat: highlight the syntax of code blocks.
- cat: fit table columns to the line width.
- cat: render GitHub alerts such as NOTE and WARNING.
- cat: render footnotes as a numbered list at the end of the document.
- cat: hide the YAML or TOML front matter unless asked to show it.
- cat: send the output to a pager on request.
- dkt: print a completion script for a given shell.
- dkt: print the manual as one roff page per command.
- cat: list the outline of a document with the anchor of each heading.
- cat: render one section chosen by its heading text or its anchor.
- toc: insert or refresh a table of contents between two HTML comment markers.
- toc: report the files whose table of contents is stale.
- lint: report a site annotation that does not hold, with the rule site-annotation.
- lint: report relative links and images that point to a missing file.
- lint: report anchors that match no heading in the file or in the linked one.
- lint: report skipped heading levels and duplicate headings.
- fmt: rewrap paragraphs to a target width without touching inline markup.
- fmt: normalise list markers and heading syntax and realign tables.
- fmt: report the files that would change or print a diff of the changes.
- rst: read reStructuredText, as Sphinx documents are written.
- cat: read a document in any format, from its extension or with --format.
- cat: write a file that no format claims as it is, with a warning.
- haproxy: convert a HAProxy documentation text to Markdown, as a format of a page of a site.
- haproxy: read tables drawn as a grid, with headers that group columns.
- haproxy: keep drawings as diagrams and split a paragraph before the list it introduces.
- haproxy: show a command with marks under it as a diagram.
- haproxy: read ordered lists, definitions that line up, columns lined up with spaces and usable in lines.
- haproxy: read paragraphs, examples and lists inside the items of a list, and notes of every kind.
- haproxy: link the keywords that start an item or a row of the matrix, and flag deprecated keywords.
- haproxy: read chapters whose number is closed with a parenthesis.
- convert: convert a document in any format to Markdown.
- html: read a document in any format, from its extension or with --format.
- theme: cut the long entries of the menus with an ellipsis and a title.
- theme: make every heading a link to itself, and show a link to copy on hover.
- theme: fold the titles of level 3 in the menu on the right of the docs theme.
- html: render Markdown as an HTML body or a page in a template, with GitHub anchors.
- html: act on site annotations written as comments: a page title and weight, a figure, a replaced region.
- html: draw a diagram block as an SVG figure.
- site: name the format of a page, markdown, rst or haproxy.
- site: show a document on the home page, and let a template add a stylesheet and change the footer.
- site: give the colours of a site for the light and the dark appearance.
- site: build a part of a site, the home page, a section or a page.
- site: give the title of a page in the properties and tell its section in the search.
- site: build a static site from Markdown documents, a properties file and templates.
- site: share templates and files between sites through a theme that each site can override.
- site: build with the docs, paper or plain theme that comes with the binary, docs by default.
- site: write an index of the titles of the pages and of their sections, unless search is off.
- site: search those titles from a palette in the docs, paper and plain themes.
- site: find a section by words given in an alias annotation, and by one slip of the keys.
- site: show the section above and the description of a page in the results.
- site: open the palette on the pages opened from it lately.
- site: leave a page out of the search with the flag no-search.
- site: let a site add a block at the top of the menu of the docs theme.
- site: let the menu and the list of headings of the docs theme scroll, and keep the current heading in view.
- site: look at sections only or pages only with a hash or a greater-than sign.
- site: highlight the section that a search result leads to.
