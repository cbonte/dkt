# fmt

Reformats Markdown: rewraps prose to a width and normalises block syntax. Markup is never rewritten,
only moved.

```
dkt fmt README.md                 # to stdout
dkt fmt --write docs/*.md         # in place
dkt fmt --check docs/*.md         # exit 1 if a file would change
dkt fmt --diff README.md          # show what would change
dkt fmt --width 0 notes.md        # one line per paragraph
```

| Option          | Default | Effect                                    |
| --------------- | ------- | ----------------------------------------- |
| `--width N`     | 80      | target line width, 0 means no wrapping    |
| `--bullet C`    | `-`     | marker for unordered lists                |
| `--write`, `-i` | off     | rewrite the files in place                |
| `--check`       | off     | print the files that would change, exit 1 |
| `--diff`        | off     | print the changed lines                   |

The table `[fmt]` of a `dkt.toml` sets `width` and `bullet` for a file.  
The file is the one of the folder of the document, or of the nearest folder above it.  
An option given on the command line wins over the table.  
A key that `[fmt]` does not know stops the command.

```toml
[fmt]
width = 100
bullet = "*"
```

## What it changes

Paragraphs are rewrapped, so hand-wrapped source lines are joined and refilled. Headings become ATX
with one space. List markers are normalised, ordered lists renumbered from their start, continuation
lines aligned under the item text. Block quotes use `> `. Tables are realigned with padded cells.
Blank lines between blocks are reduced to one, and tight lists stay tight.

## What it never changes

Emphasis, links and their destinations, code spans, escapes, entities, inline HTML and footnote
references are copied from the source byte for byte. Code blocks, HTML blocks, front matter and link
reference definitions are kept line for line.

A rewrapped line can never start a new block: a word that would open one, such as a dash or `1.`, is
kept on the same line as the word before it, rather than escaped.

Formatting a file twice gives the same result as formatting it once. The structure of the document
is unchanged apart from line breaks, and no line exceeds the width unless one unbreakable run does.
