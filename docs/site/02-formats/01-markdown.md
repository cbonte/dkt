# Markdown

Markdown is read as it is.  
The extensions `.md` and `.markdown` give the format.  
Markdown is the default for the standard input.  
A page of a site that is Markdown needs no `format`.

```
[[page]]
src = "guide/index.md"
title = "Guide"
section = "guide"
```

The page keeps what GitHub shows.  
The site adds what GitHub has no mark for, in HTML comments that GitHub does not show.

Each example has 2 tabs:

- `Source`: the text
- `Result`: the page

## Text

Emphasis, strong text, strikethrough, code, lists, quotes and rules are the ones of CommonMark.

<!-- site: widget tabs id=markdown-text-example frame=Result -->

### Source

````markdown
Some *emphasis*, some **strong text**, ~~a deletion~~ and `code`.

1. first
2. second

> A quote.

---
````

### Result

Some *emphasis*, some **strong text**, ~~a deletion~~ and `code`.

1. first
2. second

> A quote.

---

<!-- site: end -->

## Alerts

| In the Markdown                                      | On the page           |
| ---------------------------------------------------- | --------------------- |
| a block quote that starts with `[!NOTE]`             | a note                |
| `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, `[!CAUTION]` | an alert of that kind |

GitHub draws it the same way.

<!-- site: widget tabs id=markdown-alerts-example frame=Result -->

### Source

````markdown
> [!NOTE]
> A note, with the colour of its kind.

> [!WARNING]
> A warning.
````

### Result

> [!NOTE]
> A note, with the colour of its kind.

> [!WARNING]
> A warning.

<!-- site: end -->

## Tables and task lists

A table wider than the page scrolls inside its own box.

<!-- site: widget tabs id=markdown-tables-example frame=Result -->

### Source

````markdown
| Theme | Look                |
| ----- | ------------------- |
| docs  | a menu on each side |
| paper | one column of text  |

- [x] Write the page
- [ ] Publish it
````

### Result

| Theme | Look                |
| ----- | ------------------- |
| docs  | a menu on each side |
| paper | one column of text  |

- [x] Write the page
- [ ] Publish it

<!-- site: end -->

## Footnotes

The note goes to the end of the page.

<!-- site: widget tabs id=markdown-footnotes-example frame=Result -->

### Source

````markdown
A claim with a note.[^1]

[^1]: The note goes to the end of the page.
````

### Result

A claim with a note.[^1]

[^1]: The note goes to the end of the page.

<!-- site: end -->

## Code

A code block keeps its language and has a button that copies it.

<!-- site: widget tabs id=markdown-code-example frame=Result -->

### Source

````markdown
```rust
fn main() {
    println!("hello")
}
```
````

### Result

```rust
fn main() {
    println!("hello")
}
```

<!-- site: end -->

## Formulas

| In the Markdown                 | On the page               |
| ------------------------------- | ------------------------- |
| `$...$`                         | a formula in the line     |
| a `math` block, `$$` on 2 lines | a formula on its own line |

The page holds MathML.  
A browser draws it with no script.

<!-- site: widget tabs id=markdown-formulas-example frame=Result -->

### Source

````markdown
The sum $a^2 + b^2$ in a line.

```math
\int_0^1 x^2 \, dx = \frac{1}{3}
```
````

### Result

The sum $a^2 + b^2$ in a line.

```math
\int_0^1 x^2 \, dx = \frac{1}{3}
```

<!-- site: end -->

## Diagrams

| In the Markdown   | On the page                              |
| ----------------- | ---------------------------------------- |
| a `diagram` block | an SVG figure, in the colour of the text |

It stays plain text on GitHub and in the terminal.

<!-- site: widget tabs id=markdown-diagram-example frame=Result -->

### Source

````markdown
```diagram
cmd arg
|---|
  a _/
```
````

### Result

```diagram
cmd arg
|---|
  a _/
```

<!-- site: end -->

## Mermaid

A `mermaid` block is drawn as an SVG figure, as GitHub draws it, with no script on the page.  
The page draws these diagrams:

- flowcharts
- sequence diagrams
- state diagrams
- class diagrams
- entity-relationship diagrams
- pie charts
- gantt charts

A block of another kind stays a code block.

<!-- site: widget tabs id=markdown-mermaid-example frame=Result -->

### Source

````markdown
```mermaid
flowchart LR
    A[Write] --- B{Pass?}
    B ---|yes| C([Publish])
    B -.-|no| A
```

```mermaid
pie title Where the time goes
    "Writing" : 55
    "Checking" : 30
    "Publishing" : 15
```

```mermaid
gantt
    title A release
    dateFormat YYYY-MM-DD
    axisFormat %b %d
    section Write
    Draft the pages :done, draft, 2026-03-02, 5d
    Review :active, review, after draft, 3d
    section Publish
    Build the site :crit, after review, 1d
    Release :milestone, after review, 0d
```
````

### Result

```mermaid
flowchart LR
    A[Write] --- B{Pass?}
    B ---|yes| C([Publish])
    B -.-|no| A
```

```mermaid
pie title Where the time goes
    "Writing" : 55
    "Checking" : 30
    "Publishing" : 15
```

```mermaid
gantt
    title A release
    dateFormat YYYY-MM-DD
    axisFormat %b %d
    section Write
    Draft the pages :done, draft, 2026-03-02, 5d
    Review :active, review, after draft, 3d
    section Publish
    Build the site :crit, after review, 1d
    Release :milestone, after review, 0d
```

<!-- site: end -->

## Graphviz

A `dot` block holds a Graphviz graph.  
It is drawn like a Mermaid flowchart, with its clusters, its labels and its line styles.

<!-- site: widget tabs id=markdown-graphviz-example frame=Result -->

### Source

````markdown
```dot
graph deploy {
    rankdir=LR
    subgraph cluster_ci {
        label="CI"
        build -- test -- package
    }
    package -- web [label="deploy"]
    test -- build [label="fail", style=dotted]
}
```
````

### Result

```dot
graph deploy {
    rankdir=LR
    subgraph cluster_ci {
        label="CI"
        build -- test -- package
    }
    package -- web [label="deploy"]
    test -- build [label="fail", style=dotted]
}
```

<!-- site: end -->

## Links and anchors

| In the Markdown                     | On the page                         |
| ----------------------------------- | ----------------------------------- |
| a relative link to another document | a link to its page, with its anchor |
| a heading                           | a link to itself                    |
| `/`                                 | the search palette                  |

<!-- site: widget tabs id=markdown-links-example frame=Result -->

### Source

````markdown
See [the widgets](../04-widgets/01-widgets.md#tabs) and [the themes](../03-site/07-themes-example.md).
````

### Result

See [the widgets](../04-widgets/01-widgets.md#tabs) and [the themes](../03-site/07-themes-example.md).

<!-- site: end -->

## Annotations

A comment that starts with `site:` is a note for the site.  
It sets a title, a figure, a widget or a scene.  
[The annotations](../01-commands/05-html.md#annotations) and [the widgets](../04-widgets/01-widgets.md) list them.

## Left out

- a metadata block at the top of the file
- an annotation, which no reader sees
