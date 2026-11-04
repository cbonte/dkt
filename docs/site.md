# site

Builds a static site from Markdown documents that stay as GitHub shows them, and a properties file.  
The [Site](properties.md) section describes the properties file, the themes, the colours, the search, the freshness of the pages and the files for agents.

```
dkt site                                  # reads dkt.toml, writes public/
dkt site docs/dkt.toml -o out            # another file, another directory
dkt site --base-url http://localhost:8000/preview
dkt site --no-lint                        # skip the check that runs first
dkt site --only section:3.4 --only home   # build a part of the site
dkt site --docs-version 1.1               # build a version of the documentation into public/1.1
```

The paths of the properties file are read from the directory that holds it.  
The output directory, which `--output` (`-o`) names, is cleared before each build, but only when `dkt site` made it, which a `.dkt-site` file inside tells.  
Any other directory that is not empty is left alone, and the build stops.

The documents are read and rendered on several threads, as many as the cores up to 8.  
The variable `DKT_JOBS` sets the number, and `DKT_JOBS=1` builds on one thread with the least memory.

## Building a part of a site

`--only` builds a part of the site and leaves the rest of the output directory as it is.  
It can be given several times.

| Value          | What is built                                                                |
| -------------- | ---------------------------------------------------------------------------- |
| `home`         | the home page                                                                |
| `section:NAME` | the pages of a section and the index of the section                          |
| `page:SRC`     | one page, by the `src` of its properties                                     |
| `static`       | the files of the theme, of the site and of the assets                        |
| `versions`     | the root of the [versions of a documentation](versions.md), and nothing else |

The documents out of the scope are not read, so a build can run where only the documents that changed are present.  
The check runs over the documents that are built, and a link to a page that is not built goes to the address the properties give it.  
The search index keeps its entries for the pages that are not built and replaces the others, and so does the file of the widgets.

A template that lists the pages of a section shows none for a section that is not built.

```
dkt site --only section:3.4 --only home -o public
```

## The check

<!-- site: alias words="no-lint skip lint" -->

Before anything is written, the documents are checked as `dkt lint` does, with its default rules and the changes of `[lint]`.  
A finding stops the build and is printed as `file:line:column: rule: message`.  
A page hidden by a `page` annotation is not served, not listed and not linked to.

## Build from other trees

A site can pin its sources, as submodules of a release for example, so that a page that is not in the pinned tree cannot be previewed.
`dkt site --use PREFIX=PATH` writes each quoted path of the properties file that begins with PREFIX with PATH instead:

```sh
dkt site dkt.toml --use .src/soups=../guide
```

PATH is read from the folder of the properties file.
The option can be given several times, and it changes nothing in the file.
