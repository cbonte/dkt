# The rst format

Every command that takes a format reads a reStructuredText document as Markdown.
The extension `.rst` gives the format.
A page of a site names it with `format = "rst"`.

```
[[page]]
src = "api/index.rst"
title = "API"
section = "api"
```

The text is read as blocks.
A directive with no meaning for a reader of Markdown stays as preformatted text.
No line is lost.

Each example below has 3 tabs.
`Source` is the text.
`Markdown` is what dkt reads.
`Result` is the page.

## Titles and paragraphs

A title with an underline is a heading.
The adornments take their level in the order they come.
A title alone at its level is the title of the document.
A transition is a rule.
A line block keeps its breaks and its indents.

<!-- site: widget tabs id=rst-titles-example frame=Result -->

### Source

```rst
Guide
=====

Part
----

A paragraph.

----

| a line block
|   with an indent
```

### Markdown

```markdown
# Guide

## Part

A paragraph.

---

a line block\
&nbsp;&nbsp;with an indent
```

### Result

#### Guide

##### Part

A paragraph.

---

a line block\
&nbsp;&nbsp;with an indent

<!-- site: end -->

## Inline text

`:kbd:`, `:sup:`, `:sub:` and `:abbr:` give HTML.
`:guilabel:` and `:menuselection:` give bold text.
A backslash before a space joins the markup to the word.

<!-- site: widget tabs id=rst-inline-example frame=Result -->

### Source

```rst
A *emphasis*, a **strong**, ``code`` and `a link <https://example.org>`_.

Press :kbd:`Ctrl+C`, see x\ :sup:`2` and H\ :sub:`2`\ O.

Use :guilabel:`OK` and the formula :math:`a^2 + b^2`.

An address https://example.org stands for itself.
```

### Markdown

```markdown
A *emphasis*, a **strong**, `code` and [a link](https://example.org).

Press <kbd>Ctrl+C</kbd>, see x<sup>2</sup> and H<sub>2</sub>O.

Use **OK** and the formula $`a^2 + b^2`$.

An address <https://example.org> stands for itself.
```

### Result

A *emphasis*, a **strong**, `code` and [a link](https://example.org).

Press <kbd>Ctrl+C</kbd>, see x<sup>2</sup> and H<sub>2</sub>O.

Use **OK** and the formula $`a^2 + b^2`$.

An address <https://example.org> stands for itself.

<!-- site: end -->

## Lists

A definition list gives the term in bold.
A field list gives its fields in a list.
An option list gives the options in code.
What is under an item stays under it.

<!-- site: widget tabs id=rst-lists-example frame=Result -->

### Source

```rst
* alpha
* beta

  .. note::

     Under an item.

1. first
2. second

term : classifier
    The definition.

:param str name: the name
:returns: nothing

-a, --all  Show all.
```

### Markdown

```markdown
- alpha
- beta

  > [!NOTE]
  > Under an item.

1. first
2. second

- **term** (*classifier*)

  The definition.

- **name** (*str*): the name
- **Returns**: nothing

- `-a`, `--all`: Show all.
```

### Result

- alpha
- beta

  > [!NOTE]
  > Under an item.

1. first
2. second

- **term** (*classifier*)

  The definition.

- **name** (*str*): the name
- **Returns**: nothing

- `-a`, `--all`: Show all.

<!-- site: end -->

## Tables

A simple table, a grid table, `.. list-table::` and `.. csv-table::` give a table.
The first row is the header when the text gives none.

<!-- site: widget tabs id=rst-tables-example frame=Result -->

### Source

```rst
=====  =====
Name   Role
=====  =====
Ada    Dev
=====  =====

.. list-table::
   :header-rows: 1

   * - Key
     - Value
   * - a
     - 1

.. csv-table::
   :header: "x", "y"

   1, 2
```

### Markdown

```markdown
| Name | Role |
| --- | --- |
| Ada | Dev |

| Key | Value |
| --- | --- |
| a | 1 |

| x | y |
| --- | --- |
| 1 | 2 |
```

### Result

| Name | Role |
| --- | --- |
| Ada | Dev |

| Key | Value |
| --- | --- |
| a | 1 |

| x | y |
| --- | --- |
| 1 | 2 |

<!-- site: end -->

## Code and math

A paragraph that ends with `::` is followed by a code block.
`.. code::` and `.. parsed-literal::` give a code block too.

<!-- site: widget tabs id=rst-code-example frame=Result -->

### Source

```rst
Run it::

    $ dkt cat guide.rst

.. code-block:: lua

   print("hello")

>>> 1 + 1
2

.. math::

   a^2 + b^2 = c^2
```

### Markdown

````markdown
Run it:

```text
$ dkt cat guide.rst
```

```lua
print("hello")
```

```pycon
>>> 1 + 1
2
```

```math
a^2 + b^2 = c^2
```
````

### Result

Run it:

```text
$ dkt cat guide.rst
```

```lua
print("hello")
```

```pycon
>>> 1 + 1
2
```

```math
a^2 + b^2 = c^2
```

<!-- site: end -->

## Alerts and quotes

`.. tip::`, `.. important::`, `.. caution::` and `.. seealso::` give an alert of their kind.
`.. sidebar::` and `.. admonition::` give an alert with a title.
`.. rubric::` and `.. centered::` give a line in bold.
`.. pull-quote::` and `.. highlights::` give a quote.

<!-- site: widget tabs id=rst-alerts-example frame=Result -->

### Source

```rst
.. note::

   A note.

.. warning::

   A warning.

.. versionadded:: 0.3

   Added in this version.

.. topic:: A topic

   Its text.

.. epigraph::

   A quote.
```

### Markdown

```markdown
> [!NOTE]
> A note.

> [!WARNING]
> A warning.

> [!NOTE]
> **New in version 0.3.**
>
> Added in this version.

> [!NOTE]
> **A topic**
>
> Its text.

> A quote.
```

### Result

> [!NOTE]
> A note.

> [!WARNING]
> A warning.

> [!NOTE]
> **New in version 0.3.**
>
> Added in this version.

> [!NOTE]
> **A topic**
>
> Its text.

> A quote.

<!-- site: end -->

## Images

An image with no `:alt:` is named by its file.
A figure keeps its caption and its legend.

<!-- site: widget tabs id=rst-images-example frame=Result -->

### Source

```rst
.. image:: ../examples/img/before.svg

.. figure:: ../examples/img/after.svg
   :alt: After

   The caption.
```

### Markdown

```markdown
![before](../examples/img/before.svg)

![After](../examples/img/after.svg)

The caption.
```

### Result

![before](../examples/img/before.svg)

![After](../examples/img/after.svg)

The caption.

<!-- site: end -->

## Included files

The files are found next to the document.
`dkt html` and `dkt convert` look in the folder of their file.
`dkt site` looks in the folder of each page.
A file that cannot be read leaves the directive as it was.

```
.. include:: part.rst
   :start-after: START
   :end-before: END

.. literalinclude:: code.py
   :language: python
   :lines: 1-5,8

.. csv-table::
   :file: data.csv
   :header-rows: 1
```

| Directive           | Options                                                                              |
| ------------------- | ------------------------------------------------------------------------------------ |
| `include`           | `:start-after:`, `:end-before:`, `:start-line:`, `:end-line:`, `:literal:`, `:code:` |
| `literalinclude`    | `:language:`, `:lines:`, `:start-after:`, `:end-before:`                             |

`include` gives the text of the file.
`literalinclude` gives a code block.
`.. csv-table::` with `:file:` gives a table of the file.
`.. raw:: html` gives the HTML.

## References and notes

A label above a title is the anchor that `:ref:` leads to.
`:doc:` links to the file of a document, `.rst` by default.
`.. toctree::` gives a list of links to its documents.
A `toctree` marked `:hidden:` gives nothing.
A glob entry is written as code.

<!-- site: widget tabs id=rst-references-example frame=Result -->

### Source

```rst
Top
===

.. _where:

Here
----

See :ref:`where` and `Here`_ and `an address`_.

A footnote [1]_ and a substitution |name|.

.. [1] The note.

.. _an address: https://example.org

.. |name| replace:: the text
```

### Markdown

```markdown
# Top

## Here

See [Here](#here) and [Here](#here) and [an address](https://example.org).

A footnote [^1] and a substitution the text.

[^1]: The note.
```

### Result

#### Top

##### Here

See [Here](#here) and [Here](#here) and [an address](https://example.org).

A footnote [^1] and a substitution the text.

[^1]: The note.

<!-- site: end -->

## Conditions

`.. only::` keeps its content.
A tag of another builder drops it: `latex`, `pdf`, `epub`, `man`, `texinfo`, `text` and `xml`.
`not html` drops it too.
Any other tag keeps it.

<!-- site: widget tabs id=rst-conditions-example frame=Result -->

### Source

```rst
.. only:: latex

   Print only.

.. only:: html

   Page only.

.. only:: not latex

   Kept too.

.. comment line

.. contents::

Text after.
```

### Markdown

```markdown
Page only.

Kept too.

Text after.
```

### Result

Page only.

Kept too.

Text after.

<!-- site: end -->

## Domain objects

`.. function::`, `.. class::`, `.. attribute::` and the like become a heading with the signature.
A domain such as `py:` or `js:` can come before the name.
`:param:` and `:returns:` become a list under the heading.

<!-- site: widget tabs id=rst-objects-example frame=Result -->

### Source

```rst
Top
===

Part
----

.. py:function:: run(cmd, n)

   Runs the command.

   :param str cmd: the command
   :param n: the count
   :returns: nothing
```

### Markdown

```markdown
# Top

## Part

### `run(cmd, n)`

Runs the command.

- **cmd** (*str*): the command
- **n**: the count
- **Returns**: nothing
```

### Result

#### Top

##### Part

###### `run(cmd, n)`

Runs the command.

- **cmd** (*str*): the command
- **n**: the count
- **Returns**: nothing

<!-- site: end -->

## Anchors

The anchors are the ones GitHub gives.
2 headings with the same text get a number.
A site with such headings turns off the check with `[lint]` and `disable = ["heading-dup"]`.

## Left out

- a comment
- `.. contents::` and `.. index::`
- the directives that only steer a builder
- `.. raw::` of a format other than HTML

## Limitations

| In the text                                  | What the conversion does                   |
| -------------------------------------------- | ------------------------------------------ |
| a directive not named above                  | its text as a code block                   |
| a list inside a cell of a `list-table`       | flattened to text with line breaks         |
| a role that is not known                     | the text in code                           |
| a glob entry of `.. toctree::`               | not expanded                               |

The conversion does not run Sphinx.
An extension adds nothing.
