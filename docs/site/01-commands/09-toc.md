# toc

Inserts or refreshes a table of contents in a Markdown file.

```
dkt toc README.md              # print the table, or the updated document
dkt toc --write README.md      # update the file in place
dkt toc --check docs/*.md      # exit 1 if a table is stale
```

The table is written between 2 HTML comments, which you add once where it belongs:

```
<!-- toc -->
<!-- /toc -->
```

Without those markers, `dkt toc` prints the table alone so you can paste it.

| Option          | Default | Effect                                                   |
| --------------- | ------- | -------------------------------------------------------- |
| `--min-depth N` | 2       | shallowest heading level listed, so the title is skipped |
| `--max-depth N` | 4       | deepest heading level listed                             |
| `--bullet C`    | `-`     | list marker                                              |
| `--marker NAME` | `toc`   | name used in the comment markers                         |
| `--write`       | off     | update the files in place                                |
| `--check`       | off     | print the stale files and exit 1                         |

The table `[toc]` of a `dkt.toml` sets `min_depth`, `max_depth`, `bullet` and `marker` for a file.  
The file is the one of the folder of the document, or of the nearest folder above it.  
An option given on the command line wins over the table.  
A key that `[toc]` does not know stops the command.

```toml
[toc]
max_depth = 3
marker = "contents"
```

Anchors are the ones GitHub computes, duplicates numbered the same way, so the links work on GitHub
and with `dkt cat --section`.

## The GitLab tag

A paragraph that holds only `[[_TOC_]]` or `[TOC]` shows the table at its place.  
GitLab reads the same tag, in any case.  
The tag inside a quote, a list or a sentence stays text.

| Command                  | What the tag becomes                                          |
| ------------------------ | ------------------------------------------------------------- |
| `dkt cat`                | the table in the terminal                                     |
| `dkt html`, `dkt site`   | the table as a list of links                                  |
| `dkt confluence`         | a `toc` macro                                                 |

The table lists the levels that `[toc]` sets, the defaults of the options without it.

```
# Guide

[[_TOC_]]

## Install
```
