# reStructuredText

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

Each example has 3 tabs:

- `Source`: the text
- `Markdown`: the conversion
- `Result`: the page

## Titles and paragraphs

| In the text               | In the Markdown                     |
| ------------------------- | ----------------------------------- |
| a title with an underline | a heading                           |
| a transition              | a rule                              |
| a line block              | lines with their breaks and indents |

The adornments take their level in the order they come.  
A title alone at its level is the title of the document.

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

| In the text                         | In the Markdown              |
| ----------------------------------- | ---------------------------- |
| `:kbd:`, `:sup:`, `:sub:`, `:abbr:` | HTML                         |
| `:guilabel:`, `:menuselection:`     | bold text                    |
| `:math:`                            | a formula                    |
| a backslash before a space          | joins the markup to the word |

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

| In the text       | In the Markdown      |
| ----------------- | -------------------- |
| a definition list | the term in bold     |
| a field list      | a list of the fields |
| an option list    | the options in code  |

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

| In the text                         | In the Markdown |
| ----------------------------------- | --------------- |
| a simple table, a grid table        | a table         |
| `.. list-table::`, `.. csv-table::` | a table         |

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

| In the text                        | In the Markdown                |
| ---------------------------------- | ------------------------------ |
| a paragraph that ends with `::`    | a code block after it          |
| `.. code::`, `.. parsed-literal::` | a code block                   |
| `.. code-block:: lang`             | a code block with its language |
| `>>>` lines of a doctest           | a code block in `pycon`        |
| `.. math::`                        | a `math` block                 |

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

| In the text                                                  | In the Markdown       |
| ------------------------------------------------------------ | --------------------- |
| `.. tip::`, `.. important::`, `.. caution::`, `.. seealso::` | an alert of that kind |
| `.. sidebar::`, `.. admonition::`                            | an alert with a title |
| `.. rubric::`, `.. centered::`                               | a line in bold        |
| `.. pull-quote::`, `.. highlights::`                         | a quote               |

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

| In the text              | In the Markdown                       |
| ------------------------ | ------------------------------------- |
| an image with no `:alt:` | named by its file                     |
| a figure                 | the image, its caption and its legend |

<!-- site: widget tabs id=rst-images-example frame=Result -->

### Source

```rst
.. image:: ../../../examples/img/before.svg

.. figure:: ../../../examples/img/after.svg
   :alt: After

   The caption.
```

### Markdown

```markdown
![before](../../../examples/img/before.svg)

![After](../../../examples/img/after.svg)

The caption.
```

### Result

![before](../../../examples/img/before.svg)

![After](../../../examples/img/after.svg)

The caption.

<!-- site: end -->

## Widgets

| In the text                     | Widget  |
| ------------------------------- | ------- |
| `.. tabs::` and `.. tab-set::`  | `tabs`  |
| a long table                    | `table` |

A tab is one of these:

- `.. tab::`, `.. tab-item::` or `.. group-tab::`
- `.. code-tab:: lang Title`, with a code block

`:sync-group:` on a `tab-set` is the `group` of the widget.  
See [what a conversion picks](../04-widgets/01-widgets.md#what-a-conversion-picks).

<!-- site: widget tabs id=rst-tabs-widgets -->

### Source

```rst
Install
=======

.. tabs::

   .. tab:: Linux

      Run ``apt install dkt``.

   .. code-tab:: sh Shell

      dkt --version
```

### Markdown

````markdown
# Install

<!-- site: widget tabs -->

## Linux

Run `apt install dkt`.

## Shell

```sh
dkt --version
```

<!-- site: end -->
````

<!-- site: end -->

<!-- site: widget tabs id=rst-table-widgets -->

### Source

```rst
.. csv-table::
   :header: "Key", "Value"

   k1, v1
   k2, v2
   k3, v3
   k4, v4
   k5, v5
   k6, v6
   k7, v7
   k8, v8
   k9, v9
   k10, v10
   k11, v11
```

### Markdown

```markdown
<!-- site: widget table -->

| Key | Value |
| --- | --- |
| k1 | v1 |
| k2 | v2 |
| k3 | v3 |
| k4 | v4 |
| k5 | v5 |
| k6 | v6 |
| k7 | v7 |
| k8 | v8 |
| k9 | v9 |
| k10 | v10 |
| k11 | v11 |

<!-- site: end -->
```

<!-- site: end -->

## Included files

| Command                   | Looks for the files in  |
| ------------------------- | ----------------------- |
| `dkt html`, `dkt convert` | the folder of the file  |
| `dkt site`                | the folder of each page |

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

| In the text                    | In the Markdown      |
| ------------------------------ | -------------------- |
| `.. include::`                 | the text of the file |
| `.. literalinclude::`          | a code block         |
| `.. csv-table::` with `:file:` | a table of the file  |
| `.. raw:: html`                | the HTML             |

## References and notes

| In the text                      | In the Markdown                       |
| -------------------------------- | ------------------------------------- |
| a label above a title            | the anchor that `:ref:` leads to      |
| `:doc:`                          | a link to the file, `.rst` by default |
| `.. toctree::`                   | a list of links to its documents      |
| `.. toctree::` marked `:hidden:` | nothing                               |
| a glob entry of a `toctree`      | code                                  |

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

| In the text                                                                | In the Markdown |
| -------------------------------------------------------------------------- | --------------- |
| `.. only::` with `latex`, `pdf`, `epub`, `man`, `texinfo`, `text` or `xml` | dropped         |
| `.. only:: not html`                                                       | dropped         |
| `.. only::` with any other tag                                             | kept            |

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

| In the text                                                  | In the Markdown              |
| ------------------------------------------------------------ | ---------------------------- |
| `.. function::`, `.. class::`, `.. attribute::` and the like | a heading with the signature |
| `py:` or `js:` before the name                               | the domain of the object     |
| `:param:`, `:returns:`                                       | a list under the heading     |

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
