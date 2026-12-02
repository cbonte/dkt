# Use dkt from an agent

A coding agent runs dkt like any other command.  
Each command reads files or the standard input, writes to the standard output and ends.

## The loop

```
dkt fmt --write guide.md        # rewrap the prose
dkt toc --write guide.md        # refresh the table of contents between its markers
dkt lint --format json docs/    # 1 JSON object per finding
dkt site                        # check the documents, then build the site of dkt.toml
```

## Exit codes

| Command           | 0                      | 1                                                |
| ----------------- | ---------------------- | ------------------------------------------------ |
| `dkt lint`        | no finding             | a finding, or a file it cannot read              |
| `dkt fmt --check` | nothing to change      | a file to change, whose name it prints           |
| `dkt toc --check` | every table is current | a stale table, or a file without the markers     |
| `dkt site`        | the site is written    | a finding of the check, or an error of the build |

A wrong option exits with 2.

## Read the findings

`dkt lint --format json` writes 1 line per finding:

```
{"file":"guide.md","line":3,"column":5,"rule":"link-file","message":"nope.md does not exist"}
```

`dkt lint --list-rules` prints each rule with its default state.  
The table `[lint]` of the nearest `dkt.toml` sets the rules of a project, as [lint](06-lint.md) describes.

## See what a reader sees

| Command                          | Writes                                                 |
| -------------------------------- | ------------------------------------------------------ |
| `dkt cat --color never guide.md` | the document as plain text, its diagrams in characters |
| `dkt html guide.md`              | the body of the HTML page                              |
| `dkt convert --to svg flow.mmd`  | a Mermaid diagram as SVG                               |

## Avoid

- `dkt serve` listens until it is stopped. `dkt site` builds the same pages and ends.
- `dkt fmt` and `dkt toc` take files. `dkt lint` also takes a folder.

## Read the documentation

`dkt help COMMAND` prints the options of a command.  
The site of dkt writes its pages for agents, as [Files for agents](../03-site/06-agents.md) describes:

- `https://cbonte.github.io/dkt/llms.txt` links each page.
- `https://cbonte.github.io/dkt/llms-full.txt` holds the Markdown of every page.

## A block for AGENTS.md

This block goes in the `AGENTS.md` or the `CLAUDE.md` of a project whose documentation dkt checks and builds:

```markdown
## Documentation

The documentation is Markdown that dkt checks and builds.

- After editing a Markdown file, run `dkt lint --format json FILE`.
- When the project formats its Markdown with dkt, also run `dkt fmt --write FILE`.
- Fix every finding of `dkt lint` before a commit.
- Build the site with `dkt site`. Never run `dkt serve`, which does not end.
- Read a document or a diagram as text with `dkt cat --color never FILE`.
- `dkt help COMMAND` prints the options of a command.
- The guide of dkt for agents is at https://cbonte.github.io/dkt/llms.txt.
```
