# The asciidoc format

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

Each example below has 3 tabs.
`Source` is the text.
`Markdown` is what dkt reads.
`Result` is the page.

## Document and sections

`= Title` is the title of the document.
The author and revision lines under it are left out.
`==` to `======` are the headings of level 2 to 6.
`[[id]]` before a title is the anchor of that title.
`'''` is a rule.
`//` and `////` are comments, and are left out.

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

`:name: value` sets an attribute and `:name!:` unsets it.
`{name}` is its value, from the line that sets it.
A value that ends with `\` is joined to the next line.
`{nbsp}`, `{plus}` and `{amp}` stand for a character.

`ifdef`, `ifndef` and `ifeval` keep the lines up to `endif::[]`.
`ifdef::name[text]` keeps the text on one line.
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

`*strong*` and `**strong**` are bold.
`_emphasis_` and `__emphasis__` are italic.
`+++html+++` and `pass:[html]` are the HTML.
`[.line-through]#text#` is struck text.
`btn:[OK]` is bold text.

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

`xref:other.adoc[text]` links to that file.
A site serves the linked file as a page.
`footnote:name[text]` is a footnote that can be reused.
`image:file[alt]` is an inline image.

<!-- site: widget tabs id=asciidoc-links-example frame=Result -->

### Source

```asciidoc
[[where]]
== Here

See https://example.org[a link], https://example.org, link:rst.md[a file] and mailto:ada@example.org[mail].

Back to <<where>> or <<where,the title>>.

A note.footnote:[The first note.] Another.footnote:[The second note.]

Inline image:../examples/img/before.svg[Before] here.
```

### Markdown

```markdown
## Here

See [a link](https://example.org), <https://example.org>, [a file](rst.md) and [mail](mailto:ada@example.org).

Back to [Here](#here) or [the title](#here).

A note.[^1] Another.[^2]

Inline ![Before](../examples/img/before.svg) here.

[^1]: The first note.
[^2]: The second note.
```

### Result

#### Here

See [a link](https://example.org), <https://example.org>, [a file](rst.md) and [mail](mailto:ada@example.org).

Back to [Here](#here) or [the title](#here).

A note.[^1] Another.[^2]

Inline ![Before](../examples/img/before.svg) here.

[^1]: The first note.
[^2]: The second note.

<!-- site: end -->

## Blocks

`[source,lang]` on `----` is a code block with its language.
A listing keeps its text.
`subs="attributes"` replaces the attributes in it.
`....` and an indented paragraph are code blocks.
`[%hardbreaks]` on a paragraph keeps the breaks of its lines.
`TIP:`, `IMPORTANT:` and `CAUTION:` are alerts, as `NOTE:` and `WARNING:` are.
`****` is a quote with its title in bold, as `====` is.
`--` is its content.
`++++` is the HTML.
`video::file[]` and `audio::file[]` are links to the file.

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

image::../examples/img/after.svg[After]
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

![After](../examples/img/after.svg)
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

![After](../examples/img/after.svg)

<!-- site: end -->

## Lists

`*` and `-` items are a list, nested by repeating the marker.
`.` and `1.` items are a numbered list.
`* [x]` and `* [ ]` are tasks.
`term:: text` is a list with the term in bold.
`+` alone between 2 lines joins the next block to the item.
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

`|===` opens a table.
The header comes from `options="header"`, from `%header` or from a blank line under the first row.
A table without a header gets an empty one, as Markdown asks for a header row.
`cols="1,2"` gives the number of columns.
`2+|` before a cell makes it span 2 columns.
`,===` and `:===` read a row per line.
A cell with the style `a`, or `a` in `cols`, keeps its lines, with bullets for a list.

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

## Included files

`include::file[]` takes the text of the file.
The file is found next to the document.
`dkt html` and `dkt convert` look in the folder of their file.
`dkt site` looks in the folder of each page.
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
