# Themes

A theme is a set of templates and static files that draws the pages of a site.

## Theme

<!-- site: alias words="skin look style" -->

A theme is a set of `templates` and `static` files that several sites share.  
A site names one with `theme` in `[site]`, as a directory or as the name of a built-in theme.  
A directory of that name wins when it holds `templates` or `static`, so the `docs` folder of a project does not hide the theme `docs`.

| Built-in theme | What it is                                                                                                              |
| -------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `docs`         | a documentation layout: the pages of a section on the left, the headings on the right, which fold and follow the scroll |
| `paper`        | one column of text in a serif, with as little around it as possible                                                     |
| `plain`        | the system fonts and colours, a few lines of style, and a script only for the search                                    |
| `embed`        | the pages as fragments and a manifest, for an application that shows them in its own layout                             |

A site that names no theme gets `docs`.  
Its templates and files are looked up last, so a site that has all its own templates loses nothing, and the files of the theme are the only addition to its output.

In the `docs` theme, every heading below the title is a link to itself, with a button to copy its address when the pointer is over it.  
A wide table scrolls in its own box, and a long entry of a menu ends with an ellipsis and shows its text as its title.

`embed` writes no page: [Embed a site in an application](08-embed.md) tells what it writes.

Every site, with any theme, styles the alerts and the footnotes of a document with `content.css`.  
It carries [widgets](../04-widgets/01-widgets.md) and a copy button on the code blocks, with the files `widgets.css` and `widgets.js`. dkt adds them to the pages of a theme that does not load them.

This style applies inside an element of the class `dkt`.  
The built-in themes put it on the element that holds the content.  
dkt puts it on the body of a page that has no such element.

The content reads its colours from the variables `--dkt-*`, which [the style of an embedded site](08-embed.md#the-style) lists.  
A site build loads `theme-vars.css`, which gives them the variables of the theme.

| Variable of the theme | Gives           |
| --------------------- | --------------- |
| `--fg`                | `--dkt-fg`      |
| `--bg`                | `--dkt-bg`      |
| `--muted`             | `--dkt-muted`   |
| `--line`              | `--dkt-line`    |
| `--surface`           | `--dkt-surface` |
| `--accent`            | `--dkt-accent`  |
| `--mono`              | `--dkt-mono`    |

A theme of your own keeps its look with these names, and a variable that it leaves out takes the system colour.

`docs` and `paper` carry a switch between the light and the dark theme.  
On a narrow screen, every built-in theme opens the links of its header from a button.  
In `docs` and `paper`, the menu closes with a click on a link or outside it, with Escape, and when the screen gets wider.  
Without the script, the links of these 2 themes stay in the header.  
`plain` has no script for it: its button is a label for a checkbox.  
Without a choice, all 3 follow the system.

The templates of the site are looked up first, then the ones of the theme.  
The files of the theme are copied first, then the `static` files of the site, which win.  
A site can replace any template of a theme and keep the others.

Every built-in theme but `embed` has the same templates, so a site can change theme without changing anything else.

| Template              | Use                                                                                |
| --------------------- | ---------------------------------------------------------------------------------- |
| `base.html`           | the frame of every page: header, menu, footer, with the blocks `head` and `footer` |
| `page.html`           | a document                                                                         |
| `section.html`        | the index of a section                                                             |
| `index.html`          | the home page: the title, the description and the pages by section                 |
| `partials/brand.html` | what the header shows for the site, the title by default                           |

A site that wants a logo in the header writes its own `partials/brand.html`.  
A template that extends `base.html` adds a stylesheet in the block `head` and replaces the footer in the block `footer`.

The home template reads the document of the home page as `page`, and every other template reads its own document.  
`page.content` holds all of it, and `page.rest` holds what follows the title and its paragraph.  
These values of `[data]` are read:

| Value           | Use                                    |
| --------------- | -------------------------------------- |
| `install`       | a command shown on the home page       |
| `brand.favicon` | the address of an icon, under the site |

## Templates

A template is a Jinja file in the `templates` directory.  
It can extend and include the others.

| Name        | Value                                                                                                                                  |
| ----------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| `site`      | `title`, `description`, `base_url`, `base_path`, `root_path`, `lang`, `search`, `nav` and `sections`                                   |
| `sections`  | by name: `title`, `description`, `url`, `sidebar`, `pager`, `order`, `listed`, `pages` in depth-first order, and `tree`, the top pages |
| `nav`       | the menu for the page being drawn, each entry with `name`, `url` and `current`                                                         |
| `page`      | `title`, `description`, `content`, `rest`, `headings`, `path`, `url`, `section`, `trail`, `nav_title`, `weight`, `updated`, `reviewed` |
| `section`   | on an index page, the section it lists                                                                                                 |
| `data`      | the `[data]` table                                                                                                                     |
| `languages` | the same page in each language of the site, each with `code`, `name`, `url`, `current` and `missing`, none with 1 language             |
| `t`         | a function: `t("Next")` gives the word in the language of the page, or the English text without one                                    |

Each entry of `pages` has `title`, `nav_title`, `description`, `url`, `weight` and `section`.  
Each entry of `tree` has them too, with `children`, the pages below it.  
`order` is the place of a section in the order of the site, so `site.sections | items | sort(attribute="1.order")` lists them in that order.  
`listed` is true when the index document of a section links its pages, and the built-in themes then draw no list of them.  
An entry of `tree` with `folder` true is a [folder](01-properties.md#folders), which has no page, and `pages` leaves it out.  
`page.trail` lists the addresses of the pages above the page and its own, as [The tree of a section](01-properties.md#the-tree-of-a-section) tells.  
The content is HTML already, so it is not escaped.  
Everything else is, except the slash.

`site.lang` is the code of the language of the page.  
`page.lang` is the language of its text, the default one for a page not translated yet, and `page.missing` says so.  
`site.base_path` leads to the pages and the static files of the language, and `site.root_path` to the assets and the default language.  
A template that names an asset by its address writes `{{ site.root_path }}/img/x.svg`.  
`{% include "partials/languages.html" %}` draws the switch of languages in any theme.

A version of a documentation also gives `site.version` and `versions`, which [Versions of a documentation](../05-publish/01-versions.md#templates) describes.
