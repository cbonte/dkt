# dkt convert

Converts a document to Markdown, from the format it is written in.

```
dkt convert api.rst                          # to stdout
dkt convert api.rst -o api.md                # to a file
dkt convert --format haproxy configuration.txt --width 80
dkt convert --format rst < api.txt
```

| Option           | Default            | Effect                                                    |
| ---------------- | ------------------ | --------------------------------------------------------- |
| `--format NAME`  | from the extension | `markdown`, `rst`, `asciidoc`, `openapi` or `haproxy`     |
| `--output`, `-o` | stdout             | write to a file                                           |
| `--width N`      | none               | wrap the prose at N columns, 0 for one line per paragraph |
| `--to TARGET`    | `markdown`         | `markdown` or `man`                                       |
| `--section N`    | `1`                | manual section of the page, with `--to man`               |

The format comes from the extension, `.md` giving Markdown, `.rst` giving reStructuredText and
`.adoc` giving AsciiDoc, and it is Markdown for the standard input.
The document is a file, an address or the standard input.
An address starts with `http://` or `https://`. A file with any other extension, a `.txt` file included,
needs `--format`, and `dkt convert` stops without it.

The text is written as the conversion gives it: each paragraph on one line, as the source of the
format puts it. `--width` runs the result through [`dkt fmt`](fmt.md), which wraps the prose and
normalises the blocks. A Markdown document comes out unchanged, or formatted with `--width`.

Every other command that reads a format, `dkt cat`, `dkt html` and `dkt site`, reads the same
Markdown. The conversion of each format is described with it: [rst](rst.md),
[asciidoc](asciidoc.md), [openapi](openapi.md) and [haproxy](haproxy.md).

## From an address

Any document can be at an address that starts with `http://` or `https://`.

| Command                          | Reads the address                 |
| -------------------------------- | --------------------------------- |
| `dkt convert`, `dkt cat`, `dkt html` | the document                  |
| `src` of a `[[page]]` of a site  | the document, at each build       |
| `dkt fmt`, `dkt lint`, `dkt toc` | not read, they take files         |

The format comes from the last part of the address, without its query and its fragment.  
Write the `format` when that part gives none, as for a `.txt` file.  
A redirect is followed.  
The proxy of the environment is used.  
An answer that is not a success stops the command, with the address in the message.

| Limit                                          | What happens                                  |
| ---------------------------------------------- | --------------------------------------------- |
| a file that the document names, as an include  | not read                                      |
| a relative link, in a page of a site           | checked in the files of the site, and refused |

A page of a site at an address takes its `url` from that last part.  
Give it a `title`.

## Manual page

`--to man` writes the document as a manual page in roff.

| In the document      | In the page                         |
| -------------------- | ----------------------------------- |
| the level 1 heading  | the title, in capitals              |
| a level 2 heading    | a section                           |
| a level 3 heading    | a subsection                        |
| a table              | a `tbl` table with a bold header    |
| a link               | its text, then its address          |
| a code block         | text that is not filled             |

`--width` does not go with `--to man`.

```
dkt convert --to man --section 1 dkt.md -o dkt.1
man ./dkt.1
```
