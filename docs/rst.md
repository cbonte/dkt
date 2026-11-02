# The rst format

A document written in reStructuredText, as Sphinx documents are, is read as Markdown by every
command that takes a format: `dkt html api.rst`, or a page of a site with `format = "rst"`, which
the extension `.rst` gives.

```
[[page]]
src = "api/index.rst"
title = "API"
section = "api"
```

The text is read as blocks. A directive that has no meaning for a reader of Markdown stays as
preformatted text, so the conversion does not lose a line.

## Titles and paragraphs

| In the text                                         | In the Markdown                                           |
| --------------------------------------------------- | --------------------------------------------------------- |
| a title with an underline, and maybe an overline    | a heading, one level per adornment in the order it came   |
| a title that is alone at its level                  | the title of the document, and the others move up         |
| a paragraph                                         | a paragraph                                               |
| a transition, a line of punctuation alone           | a rule                                                    |
| a line block with `\|`                              | lines that keep their breaks and their indent             |

## Inline text

| In the text                                          | In the Markdown                                         |
| ---------------------------------------------------- | ------------------------------------------------------- |
| `**strong**`, `*emphasis*` and ` ``code`` `          | the same                                                |
| `` `text` ``                                         | code                                                    |
| `` `text <address>`_ `` and `` `Title`_ ``           | a link                                                  |
| an address that starts with `http`                   | a link to itself                                        |
| `:kbd:`, `:sup:`, `:sub:`, `:abbr:`                  | the matching HTML                                       |
| `:guilabel:` and `:menuselection:`                   | bold text                                               |
| `:math:`                                             | inline math                                             |

## Lists and tables

| In the text                                                                | In the Markdown                                                    |
| -------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| a bullet list, a numbered list, `(1)` and `1)` numbers, and what is under an item | a list, with the blocks under each item                     |
| a definition list, with `term : classifier`                                | a list with the term in bold and the definition under it           |
| a field list such as `:param str name: text`                               | a list of the fields, with the name and the type                   |
| an option list such as `-a, --all  text`                                   | a list with the options in code                                    |
| a grid table, a simple table, `.. list-table::`, `.. csv-table::`          | a table, with the first row as header when the text gives none     |

## Code and math

| In the text                                                  | In the Markdown                            |
| ------------------------------------------------------------ | ------------------------------------------ |
| a paragraph that ends with `::`, then an indented block      | a paragraph, and a code block              |
| `>>>` lines of a doctest                                     | a code block in `pycon`                    |
| `.. code-block:: lua`, `.. code::`, `.. parsed-literal::`    | a code block with its language             |
| `.. math::`                                                  | a `math` block                             |

## Alerts and quotes

| In the text                                                                   | In the Markdown                              |
| ----------------------------------------------------------------------------- | -------------------------------------------- |
| `.. note::`, `.. warning::`, `.. important::`, `.. tip::`, `.. caution::`, `.. seealso::` | an alert of the matching kind   |
| `.. versionadded::`, `.. versionchanged::`, `.. deprecated::`                 | an alert that says it, with the version      |
| `.. topic::`, `.. sidebar::`, `.. admonition::`                               | an alert with the title in bold              |
| `.. rubric::`, `.. centered::`                                                | a line in bold                               |
| `.. epigraph::`, `.. pull-quote::`, `.. highlights::`                         | a quote                                      |

## Images and files

| In the text                          | In the Markdown                                                     |
| ------------------------------------ | ------------------------------------------------------------------- |
| `.. image::`                         | an image, named by its file when it has no `:alt:`                  |
| `.. figure::`                        | the image, then its caption and its legend as paragraphs            |
| `.. raw:: html`                      | the HTML                                                            |
| `.. include::`                       | the text of the file, found next to the document                    |

An `include` takes the options `:start-after:`, `:end-before:`, `:start-line:`, `:end-line:`,
`:literal:` and `:code:`. A file that cannot be read leaves the directive as it was written. The
files are looked for next to the document, so `dkt html` and `dkt convert` take the folder of their
file, and `dkt site` the folder of each page.

## References and notes

| In the text                                                       | In the Markdown                                        |
| ----------------------------------------------------------------- | ------------------------------------------------------ |
| `.. _label:` above a title                                        | the anchor that `:ref:` leads to                       |
| `.. _name: address`, `.. __: address`, `name_` and `` `text`__ `` | a link                                                 |
| `:ref:`, `:func:`, `:class:`, `:attr:` and the roles of a domain  | a link to the title or to the object                   |
| `.. [1]`, `.. [#]`, `.. [#name]`, `.. [*]`, `.. [CIT]` and `[1]_` | a footnote, numbered as the text numbers it            |
| `.. \|name\| replace::`, `image::` and `unicode::`, and `\|name\|` | the text, the image or the character where the name is used |
| `.. toctree::`                                                    | the list of its entries, unless it is `:hidden:`       |

## Domain objects

| In the text                                                                      | In the Markdown                                |
| -------------------------------------------------------------------------------- | ---------------------------------------------- |
| `.. function::`, `.. class::`, `.. attribute::` and the like, with a domain such as `py:` or `js:` | a heading with the signature, then what describes it |

The fields of an object, `:param:`, `:returns:` and the like, become a list under its heading.

## Anchors

The anchors are the ones GitHub gives, so 2 headings with the same text get the numbers that a page
gives them. A check that stops on repeated headings is turned off for such a site with `[lint]` and
`disable = ["heading-dup"]`.

## Left out

These have no counterpart in Markdown and are left out:

- a comment
- `.. contents::` and `.. index::`
- the directives that only steer a builder
- `.. raw::` of a format other than HTML

## Limitations

| In the text                                                  | What the conversion does                                                   |
| ------------------------------------------------------------ | -------------------------------------------------------------------------- |
| a directive that the lists above do not name                 | its text as a code block, with its options                                 |
| `.. literalinclude::` and the `:file:` of `.. csv-table::`   | not read, the directive stays as a code block                              |
| `.. only::`                                                  | the content is kept whatever builder the condition names                   |
| a list inside a cell of a `list-table`                       | the list is flattened to text with line breaks                             |
| a role that is not known                                     | the text in code                                                           |
| `:doc:` and a reference to a label that does not exist       | the text, with no link                                                     |
| a substitution that is not defined                           | the name as written, with its bars escaped                                 |
| an entry of `.. toctree::` with a glob                       | not expanded, and the item is cut to what follows the last slash           |

The conversion reads the text of a document, not the project around it. It does not run Sphinx, so
nothing that an extension adds is known, and a cross reference to another document stays what the
text says.
