# convert

Converts a document to Markdown, from the format it is written in.

```
dkt convert api.rst                          # to stdout
dkt convert api.rst -o api.md                # to a file
dkt convert --format haproxy configuration.txt --width 80
dkt convert --format rst < api.txt
```

| Option           | Default            | Effect                                                                                        |
| ---------------- | ------------------ | --------------------------------------------------------------------------------------------- |
| `--format NAME`  | from the extension | `markdown`, `rst`, `asciidoc`, `openapi` or `haproxy`, and `mermaid` or `dot` with `--to svg` |
| `--output`, `-o` | stdout             | write to a file                                                                               |
| `--width N`      | none               | wrap the prose at N columns, 0 for one line per paragraph                                     |
| `--to TARGET`    | `markdown`         | `markdown`, `man`, `confluence` or `svg`                                                      |
| `--section N`    | `1`                | manual section of the page, with `--to man`                                                   |
| `--render NAME`  | none               | keep the conditional blocks that `[render.NAME]` admits, and remove the others                |

The format comes from the extension, `.md` giving Markdown, `.rst` giving reStructuredText and `.adoc` giving AsciiDoc, and it is Markdown for the standard input.  
The document is a file, an address or the standard input.  
An address starts with `http://` or `https://`.  
A file with any other extension, a `.txt` file included, needs `--format`, and `dkt convert` stops without it.

The text is written as the conversion gives it: each paragraph on one line, as the source of the format puts it.  
`--width` runs the result through [`dkt fmt`](04-fmt.md), which wraps the prose and normalises the blocks.  
A Markdown document comes out unchanged, or formatted with `--width`.

Without `--render`, every [conditional block](../03-site/09-conditions.md) is kept, whatever the target.  
`--render NAME` reads `[render.NAME]` in the `dkt.toml` of the folder of the document, or of the nearest folder above it.  
The standard input starts the search from the current folder.  
`dkt convert` stops when it finds no `dkt.toml`, or when that file has no `[render.NAME]`.

Every other command that reads a format, `dkt cat`, `dkt html` and `dkt site`, reads the same Markdown.  
The conversion of each format is described with it: [rst](../02-formats/02-rst.md), [asciidoc](../02-formats/03-asciidoc.md), [openapi](../02-formats/04-openapi.md) and [haproxy](../02-formats/05-haproxy.md).

## From an address

Any document can be at an address that starts with `http://` or `https://`.

| Command                              | Reads the address           |
| ------------------------------------ | --------------------------- |
| `dkt convert`, `dkt cat`, `dkt html` | the document                |
| `src` of a `[[page]]` of a site      | the document, at each build |
| `dkt fmt`, `dkt lint`, `dkt toc`     | not read, they take files   |

The format comes from the last part of the address, without its query and its fragment.  
Write the `format` when that part gives none, as for a `.txt` file.  
A redirect is followed.  
The proxy of the environment is used.  
An answer that is not a success stops the command, with the address in the message.

| Limit                                         | What happens                                  |
| --------------------------------------------- | --------------------------------------------- |
| a file that the document names, as an include | not read                                      |
| a relative link, in a page of a site          | checked in the files of the site, and refused |

A page of a site at an address takes its `url` from that last part.  
Give it a `title`.

## Manual page

`--to man` writes the document as a manual page in roff.

| In the document     | In the page                      |
| ------------------- | -------------------------------- |
| the level 1 heading | the title, in capitals           |
| a level 2 heading   | a section                        |
| a level 3 heading   | a subsection                     |
| a table             | a `tbl` table with a bold header |
| a link              | its text, then its address       |
| a code block        | text that is not filled          |

`--width` does not go with `--to man`.

```
dkt convert --to man --section 1 dkt.md -o dkt.1
man ./dkt.1
```

## Confluence

`--to confluence` writes the document in the storage format of Confluence.

| In the document                | In the page                             |
| ------------------------------ | --------------------------------------- |
| a heading                      | a heading, which Confluence anchors     |
| a link to `#heading`           | a link to the text of that heading      |
| a link to an address           | a link                                  |
| an alert `NOTE` or `IMPORTANT` | an `info` macro, blue                   |
| an alert `TIP`                 | a `tip` macro, green                    |
| an alert `WARNING`             | a `note` macro, yellow                  |
| an alert `CAUTION`             | a `warning` macro, red                  |
| its first line in bold         | the `title` of the macro                |
| a code block                   | a `code` macro                          |
| a task list                    | a task list                             |
| a list of some tasks           | a list, with `[x]` and `[ ]` as text    |
| an image at an address         | an image from that address              |
| an image of a file             | an image of the attachment of that name |
| a footnote                     | a number, then the text at the end      |

A code block keeps its language, under the name Confluence gives it, or as the fence writes it.  
A `<br>` tag breaks the line, in a table cell too.  
A comment of the document is left out.  
`--width` does not go with `--to confluence`.

Confluence has no equivalent of a drawing or of a widget, so the page holds a degraded form.

| In the document                       | In the page                                            |
| ------------------------------------- | ------------------------------------------------------ |
| a `mermaid`, `diagram` or `dot` block | a `code` macro of the source, titled with the language |
| an `ansi` block                       | a `code` macro of the text without its colours         |
| a widget                              | the blocks it holds, in the order of the document      |

A widget that reads its content from a file with `src` holds no block to write.  
On a page that [`dkt confluence`](02-confluence.md#diagrams) writes, a diagram that dkt draws is an SVG attachment instead.

```
dkt convert --to confluence dkt.md -o dkt.xhtml
```

## SVG

`--to svg` writes a diagram as an SVG file, for an `<img>` of a page.

| Input                                              | Output                                                         |
| -------------------------------------------------- | -------------------------------------------------------------- |
| a `.mmd` or `.mermaid` file, or `--format mermaid` | 1 SVG, to stdout or to the file of `-o`                        |
| a `.dot` or `.gv` file, or `--format dot`          | 1 SVG, to stdout or to the file of `-o`                        |
| a document                                         | 1 SVG for each `mermaid` or `dot` block, in the folder of `-o` |

```
dkt convert flow.mmd --to svg -o flow.svg
dkt convert --format dot --to svg < graph.gv > graph.svg
dkt convert guide.md --to svg -o img
```

The diagrams of a document are written as `NAME-1.svg`, `NAME-2.svg` and so on, in the order of the document, `NAME` being the name of the document without its extension.  
A document read from the standard input gives `diagram-1.svg`.  
The diagrams are drawn as [`dkt html`](05-html.md) draws them in a page.

The strokes and the text take `currentColor`.  
A rule `svg:root` gives them the colour of text of the reader, light or dark, when the file is shown by an `<img>`.  
The same SVG written inside a page takes the colour of the page instead.

| The command stops on                                           |
| -------------------------------------------------------------- |
| a diagram whose type or syntax dkt does not draw               |
| a document without a `mermaid` or `dot` block, or without `-o` |
| `--width`                                                      |
