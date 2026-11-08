# AsciiDoc

Every command that takes a format reads an AsciiDoc document as Markdown.  
The extensions `.adoc`, `.asciidoc` and `.asc` give the format.  
A page of a site names it with `format = "asciidoc"`.

```
[[page]]
src = "guide/index.adoc"
title = "Guide"
section = "guide"
```

The text is read as blocks.  
A line that only steers a builder is left out.

Each example has 3 tabs:

- `Source`: the text
- `Markdown`: the conversion
- `Result`: the page

## Document and sections

| In the text                            | In the Markdown           |
| -------------------------------------- | ------------------------- |
| `= Title`                              | the title of the document |
| the author and revision lines under it | left out                  |
| `==` to `======`                       | headings of level 2 to 6  |
| `[[id]]` before a title                | the anchor of that title  |
| `'''`                               | a rule                    |
| `//`, `////`                           | a comment, left out       |

<!-- site: widget tabs id=asciidoc-sections-example frame=Result -->

### Source

```asciidoc
= Guide
Jane Doe
v1.0

[[intro]]
== Introduction

A paragraph.

'''

// A comment that is left out.

=== Detail

More text.
```

### Markdown

```markdown
# Guide

## Introduction

A paragraph.

---

### Detail

More text.
```

### Result

#### Guide

##### Introduction

A paragraph.

---

###### Detail

More text.

<!-- site: end -->

## Attributes and conditions

| In the text                 | In the Markdown                       |
| --------------------------- | ------------------------------------- |
| `:name: value`              | sets an attribute                     |
| `:name!:`                   | unsets it                             |
| `{name}`                    | the value, from the line that sets it |
| a value that ends with `\` | joined to the next line               |
| `{nbsp}`, `{plus}`, `{amp}` | a character                           |
| `ifdef`, `ifndef`, `ifeval` | keep the lines up to `endif::[]`      |
| `ifdef::name[text]`         | keeps the text on one line            |

`ifeval` reads `==`, `!=`, `<`, `>`, `<=` and `>=`.

<!-- site: widget tabs id=asciidoc-attributes-example frame=Result -->

### Source

```asciidoc
:name: dkt
:count: 3

{name} counts {count}.

ifdef::name[]
The name is set.
endif::[]

ifndef::other[]
The other is not set.
endif::[]

ifeval::[{count} > 2]
The count is above 2.
endif::[]
```

### Markdown

```markdown
dkt counts 3.

The name is set.

The other is not set.

The count is above 2.
```

### Result

dkt counts 3.

The name is set.

The other is not set.

The count is above 2.

<!-- site: end -->

## Inline text

| In the text                  | In the Markdown |
| ---------------------------- | --------------- |
| `*strong*`, `**strong**`     | bold            |
| `_emphasis_`, `__emphasis__` | italic          |
| `+++html+++`, `pass:[html]`  | the HTML        |
| `[.line-through]#text#`      | struck text     |
| `btn:[OK]`                   | bold text       |

<!-- site: widget tabs id=asciidoc-inline-example frame=Result -->

### Source

```asciidoc
*strong*, _emphasis_, `code`, **un**constrained, #marked#, H~2~O and x^2^.

A hard break +
inside a paragraph.

Press kbd:[Ctrl+C], click btn:[OK] and open menu:File[Save > Save As].

The formula stem:[x^2 + y^2] and the raw pass:[<b>html</b>].
```

### Markdown

```markdown
**strong**, *emphasis*, `code`, **un**constrained, <mark>marked</mark>, H<sub>2</sub>O and x<sup>2</sup>.

A hard break\
inside a paragraph.

Press <kbd>Ctrl</kbd>+<kbd>C</kbd>, click **OK** and open **File** > **Save** > **Save As**.

The formula $x^2 + y^2$ and the raw <b>html</b>.
```

### Result

**strong**, *emphasis*, `code`, **un**constrained, <mark>marked</mark>, H<sub>2</sub>O and x<sup>2</sup>.

A hard break\
inside a paragraph.

Press <kbd>Ctrl</kbd>+<kbd>C</kbd>, click **OK** and open **File** > **Save** > **Save As**.

The formula $x^2 + y^2$ and the raw <b>html</b>.

<!-- site: end -->

## Links and notes

| In the text             | In the Markdown               |
| ----------------------- | ----------------------------- |
| `xref:other.adoc[text]` | a link to that file           |
| `footnote:name[text]`   | a footnote that can be reused |
| `image:file[alt]`       | an inline image               |

A site serves the linked file as a page.

<!-- site: widget tabs id=asciidoc-links-example frame=Result -->

### Source

```asciidoc
[[where]]
== Here

See https://example.org[a link], https://example.org, link:02-rst.md[a file] and mailto:ada@example.org[mail].

Back to <<where>> or <<where,the title>>.

A note.footnote:[The first note.] Another.footnote:[The second note.]

Inline image:../../../examples/img/before.svg[Before] here.
```

### Markdown

```markdown
## Here

See [a link](https://example.org), <https://example.org>, [a file](02-rst.md) and [mail](mailto:ada@example.org).

Back to [Here](#here) or [the title](#here).

A note.[^1] Another.[^2]

Inline ![Before](../../../examples/img/before.svg) here.

[^1]: The first note.
[^2]: The second note.
```

### Result

#### Here

See [a link](https://example.org), <https://example.org>, [a file](02-rst.md) and [mail](mailto:ada@example.org).

Back to [Here](#here) or [the title](#here).

A note.[^1] Another.[^2]

Inline ![Before](../../../examples/img/before.svg) here.

[^1]: The first note.
[^2]: The second note.

<!-- site: end -->

## Blocks

| In the text                      | In the Markdown                      |
| -------------------------------- | ------------------------------------ |
| `[source,lang]` on `----`        | a code block with its language       |
| `....`, an indented paragraph    | a code block                         |
| `TIP:`, `IMPORTANT:`, `CAUTION:` | an alert, as `NOTE:` and `WARNING:`  |
| `****`, `====`                   | a quote with its title in bold       |
| `--`                             | its content                          |
| `++++`                           | the HTML                             |
| `video::file[]`, `audio::file[]` | a link to the file                   |
| `subs="attributes"` on a listing | the attributes replaced in its lines |
| `[%hardbreaks]` on a paragraph   | the breaks of its lines kept         |

A listing keeps its text.

<!-- site: widget tabs id=asciidoc-blocks-example frame=Result -->

### Source

```asciidoc
[source,rust]
----
fn main() {}
----

....
plain text
....

NOTE: A note.

[WARNING]
====
A warning around a block.
====

[quote, Ada Lovelace, Notes]
____
The engine might compose music.
____

.An example
====
Its content.
====

[stem]
++++
a + b
++++

image::../../../examples/img/after.svg[After]
```

### Markdown

````markdown
```rust
fn main() {}
```

```
plain text
```

> [!NOTE]
> A note.

> [!WARNING]
> A warning around a block.

> The engine might compose music.
>
> -- Ada Lovelace, Notes

> **An example**
>
> Its content.

```math
a + b
```

![After](../../../examples/img/after.svg)
````

### Result

```rust
fn main() {}
```

```
plain text
```

> [!NOTE]
> A note.

> [!WARNING]
> A warning around a block.

> The engine might compose music.
>
> -- Ada Lovelace, Notes

> **An example**
>
> Its content.

```math
a + b
```

![After](../../../examples/img/after.svg)

<!-- site: end -->

## Lists

| In the text               | In the Markdown                        |
| ------------------------- | -------------------------------------- |
| `*` and `-` items         | a list, nested by repeating the marker |
| `.` and `1.` items        | a numbered list                        |
| `* [x]`, `* [ ]`          | a task                                 |
| `term:: text`             | the term in bold                       |
| `+` alone between 2 lines | the next block joins the item          |

A marker of another kind opens a list inside the last item.  
A paragraph between 2 lists keeps them apart.

<!-- site: widget tabs id=asciidoc-lists-example frame=Result -->

### Source

```asciidoc
* alpha
** nested
* beta

A paragraph keeps the lists apart.

. first
. second

Another paragraph.

* [x] done
* [ ] open

CPU:: The processor.
RAM:: The memory.

* an item
+
With a second paragraph.
+
----
and a code block
----
```

### Markdown

````markdown
- alpha
  - nested
- beta

A paragraph keeps the lists apart.

1. first
2. second

Another paragraph.

- [x] done
- [ ] open

- **CPU**: The processor.
- **RAM**: The memory.

- an item

  With a second paragraph.

  ```
  and a code block
  ```
````

### Result

- alpha
  - nested
- beta

A paragraph keeps the lists apart.

1. first
2. second

Another paragraph.

- [x] done
- [ ] open

- **CPU**: The processor.
- **RAM**: The memory.

- an item

  With a second paragraph.

  ```
  and a code block
  ```

<!-- site: end -->

## Tables

| In the text                      | In the Markdown                                |
| -------------------------------- | ---------------------------------------------- |
| `\|===`                         | opens a table                                  |
| `options="header"`, `%header`    | the header row                                 |
| a blank line under the first row | the header row                                 |
| `cols="1,2"`                     | the number of columns                          |
| `2+\|` before a cell            | the cell spans 2 columns                       |
| `,===`, `:===`                   | a row per line                                 |
| style `a`, or `a` in `cols`      | the lines of the cell, with bullets for a list |

A table without a header gets an empty one.

<!-- site: widget tabs id=asciidoc-tables-example frame=Result -->

### Source

```asciidoc
[%header,cols="2,1"]
|===
|Name |Role
|Ada |Engineer
2+|A cell over 2 columns
|===

[cols="1a,1"]
|===
|* a list
* in a cell
|text
|===

,===
x,y
1,2
,===
```

### Markdown

```markdown
| Name | Role |
| --- | --- |
| Ada | Engineer |
| A cell over 2 columns |  |

|  |  |
| --- | --- |
| • a list<br>• in a cell | text |

|  |  |
| --- | --- |
| x | y |
| 1 | 2 |
```

### Result

| Name | Role |
| --- | --- |
| Ada | Engineer |
| A cell over 2 columns |  |

|  |  |
| --- | --- |
| • a list<br>• in a cell | text |

|  |  |
| --- | --- |
| x | y |
| 1 | 2 |

<!-- site: end -->

## Widgets

| In the text                | Widget  |
| -------------------------- | ------- |
| `[tabs]` on an example block | `tabs`  |
| a long table               | `table` |

Each term of the `[tabs]` block is a tab.  
See [what a conversion picks](../04-widgets/01-widgets.md#what-a-conversion-picks).

<!-- site: widget tabs id=asciidoc-tabs-widgets -->

### Source

```asciidoc
= Install

[tabs]
====
Linux::
+
Run `apt install dkt`.

macOS::
+
Run `brew install dkt`.
====
```

### Markdown

```markdown
# Install

<!-- site: widget tabs -->

## Linux

Run `apt install dkt`.

## macOS

Run `brew install dkt`.

<!-- site: end -->
```

<!-- site: end -->

<!-- site: widget tabs id=asciidoc-table-widgets -->

### Source

```asciidoc
[%header]
|===
|Key |Value
|k1 |v1
|k2 |v2
|k3 |v3
|k4 |v4
|k5 |v5
|k6 |v6
|k7 |v7
|k8 |v8
|k9 |v9
|k10 |v10
|k11 |v11
|===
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

`include::file[]` takes the text of the file.

| Command                   | Looks for the file in   |
| ------------------------- | ----------------------- |
| `dkt html`, `dkt convert` | the folder of the file  |
| `dkt site`                | the folder of each page |

A file that cannot be read leaves the line as it was.

```
include::part.adoc[]
include::part.adoc[lines=1..5;8]
include::part.adoc[tag=intro]
include::part.adoc[leveloffset=+1]
```

| Option               | Effect                            |
| -------------------- | --------------------------------- |
| `lines=1..5;8`       | keeps these lines                 |
| `tag=name`           | keeps a tagged region             |
| `tags=a;b`           | keeps several regions             |
| `leveloffset=+1`     | moves the titles                  |

## Anchors

The anchors are the ones GitHub gives.  
2 headings with the same text get a number.  
A site with such headings turns off the check with `[lint]` and `disable = ["heading-dup"]`.

## Limitations

| In the text                                 | What the conversion does             |
| ------------------------------------------- | ------------------------------------ |
| a table inside a table                      | not read                             |
| a cell with the style `a`                   | no list or block inside              |
| `subs` other than `attributes`              | not read                             |
| an attribute in an included file name       | not replaced, the file is not found  |
| the role of a block, `[.lead]`              | left out                             |
| `asciimath`                                 | read by the page as LaTeX            |

The conversion does not run Asciidoctor.  
An extension adds nothing.  
An attribute set on the command line of a build is not set.
