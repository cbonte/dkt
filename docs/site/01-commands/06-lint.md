# lint

Checks Markdown links, anchors and heading structure. No network access: only what is in the file
tree is verified.

```
dkt lint README.md
dkt lint docs/                 # walks the directory for .md files
dkt lint --format json docs/   # one JSON object per finding
```

Findings are printed as `file:line:column: rule: message` and the exit code is 1 when there is any.
`--list-rules` prints the rules with their default state.

| Rule                | Default | Check                                                                                                                                                                                                      |
| ------------------- | ------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `link-file`         | on      | a relative link or image target, or a widget file, that does not exist                                                                                                                                     |
| `link-anchor`       | on      | a `#anchor` that matches no heading, in this file or in a linked one                                                                                                                                       |
| `link-ref`          | on      | a reference link with no definition, and a definition nobody uses                                                                                                                                          |
| `heading-skip`      | on      | a heading level that jumps by more than one                                                                                                                                                                |
| `heading-dup`       | on      | 2 headings that produce the same anchor                                                                                                                                                                    |
| `image-alt`         | on      | an image with no alt text                                                                                                                                                                                  |
| `site-annotation`   | on      | a `<!-- site: ... -->` comment that does not hold, a `replace` or `widget` with no `end`, a widget file that does not read, a scene step that names an id its figure lacks, a condition that does not hold |
| `colors-contrast`   | on      | text colours of a site whose contrast is under 4.5 to 1, in `dkt site` only                                                                                                                                |
| `i18n-missing`      | on      | a document whose twin, `NAME.CODE.md`, is missing in a language that other documents have a twin in                                                                                                        |
| `narration-missing` | on      | a clip of a `narration` that `dkt narration record` has not recorded                                                                                                                                       |
| `narration-stale`   | on      | a clip recorded from another text, voice, format or engine                                                                                                                                                 |
| `narration-edited`  | on      | a clip whose file is not the one that `dkt narration record` wrote                                                                                                                                         |
| `narration-signs`   | on      | a spoken text that holds a sign a voice reads aloud, such as `/`, `_` or `=`                                                                                                                               |
| `page-stale`        | off     | a page overdue for a review, with `stale_after` of `[lint]`                                                                                                                                                |
| `heading-single-h1` | off     | more than one level one heading                                                                                                                                                                            |
| `fence-lang`        | off     | a fenced code block with no language                                                                                                                                                                       |
| `trailing-space`    | off     | trailing whitespace that is not a hard break                                                                                                                                                               |
| `line-length`       | off     | a line over `--line-length`, code and URLs excluded                                                                                                                                                        |

Turn rules off with `--disable RULE` and on with `--enable RULE`, repeating either.

The table `[lint]` of a `dkt.toml` sets the rules of a file, with `enable` and `disable`, and `stale_after` for `page-stale`.  
The file is the one of the folder of the document, or of the nearest folder above it, and `dkt site` reads the same table.  
`--enable` and `--disable` win over the table.  
A key that `[lint]` does not know stops the command.

The narration rules read the `dkt.toml` of the folder of a document, or of the nearest folder above it, for the format, the voices, the languages and `narration.lock`.  
Without it, only `narration-signs` is checked for that document.  
See [narration](10-narration.md).

The rule `site-annotation` checks the [conditions](../03-site/09-conditions.md) of every document, whatever the render.  
With the `dkt.toml` of a document, it checks that each name is declared in `[conditions]`, and reports a declaration that does not hold on that `dkt.toml`.

A widget file is the file that a `table` or a `replay` widget names with `src`.
The check reads it as the site reads it, so it finds what would stop the build.

Anchors are the ones GitHub computes, so a link that passes here works on GitHub. Explicit `id` and
`name` attributes in HTML count as anchors too.
