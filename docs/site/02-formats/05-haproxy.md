# HAProxy

Every command that takes a format reads a HAProxy documentation text as Markdown.  
A text such as `doc/configuration.txt`, `doc/intro.txt` or `doc/management.txt` is a page of a site.  
The site converts it when it builds and when it checks.  
The text stays as HAProxy writes it.

```
[[page]]
src = "3.4/configuration.txt"
format = "haproxy"
section = "3.4"
```

Write the `format` of a `.txt` file.  
The pages of a site are listed in its properties file.  
A version that has no management guide does not list one.

| Command                       | What it does                          |
| ----------------------------- | ------------------------------------- |
| `dkt convert`                 | gives the Markdown                    |
| `dkt cat`                     | shows the text on the terminal        |
| `dkt cat --section NAME`      | shows 1 keyword or 1 chapter          |
| `dkt html`                    | renders the text                      |

Each of them takes `--format haproxy`.

Each example has 3 tabs:

- `Source`: the text
- `Markdown`: the conversion
- `Result`: the page

## How the text is read

The text is read in one pass.  
What is not recognised stays as preformatted text.  
No line is lost.

HAProxy wraps its text at 80 columns.  
A line that ends with `.`, `?`, `!`, `:`, `;` or an ellipsis stops there on purpose.  
The conversion writes it as a line break, with 2 spaces at the end of the line.  
The other lines join with a space.

A line that ends near the width only wraps.  
A line whose next word could not have come in only wraps.

## The banner and the chapters

| In the text                             | In the Markdown                                  |
| --------------------------------------- | ------------------------------------------------ |
| the banner                              | the title, with the version after its first word |
| `Summary`                               | a list of links                                  |
| a numbered title underlined with dashes | a heading, 1 level per number                    |
| `section 2`                             | a link to that heading                           |

<!-- site: widget tabs id=haproxy-chapters-example frame=Result -->

### Source

```text
                          ----------------------
                          HAProxy
                          Configuration Manual
                          ----------------------
                          version 3.4
                          2026/06/03


Summary
-------

1.    Quick introduction
2.    Proxies

1. Quick introduction
---------------------

HAProxy is a proxy.
Its keywords are listed in section 2.

2. Proxies
----------

A frontend listens.
```

### Markdown

```markdown
# HAProxy 3.4 Configuration Manual

Version 3.4, 2026/06/03.

## Summary

- [1. Quick introduction](#1-quick-introduction)
- [2. Proxies](#2-proxies)

## 1. Quick introduction

HAProxy is a proxy.  
Its keywords are listed in [section 2](#2-proxies).

## 2. Proxies

A frontend listens.
```

### Result

#### HAProxy 3.4 Configuration Manual

Version 3.4, 2026/06/03.

##### Summary

- [1. Quick introduction](#1-quick-introduction)
- [2. Proxies](#2-proxies)

##### 1. Quick introduction

HAProxy is a proxy.  
Its keywords are listed in [section 2](#2-proxies).

##### 2. Proxies

A frontend listens.

<!-- site: end -->

## Keywords

| In the text                           | In the Markdown                                    |
| ------------------------------------- | -------------------------------------------------- |
| a keyword                             | a heading with its name                            |
| its syntax lines                      | a code block                                       |
| a keyword defined in several chapters | its name for the reference, then the chapter title |
| `May be used in sections`             | a table of the sections                            |
| `Usable in`                           | a table of the places                              |
| `See also`                            | a line                                             |

The labels of a keyword keep the words of the text:

- `May be used in the following contexts`
- `May be used in sections`
- `Usable in`
- `Arguments`
- `Example` and `Examples`
- `See also`

| Mark           | In the Markdown       |
| -------------- | --------------------- |
| `yes`          | `✓ yes`          |
| `no`           | `✗ no`           |
| any other mark | as the text writes it |

A group written once above its places stays a row on top.

<!-- site: widget tabs id=haproxy-keywords-example frame=Result -->

### Source

```text
2. Keywords
-----------

bind <address>
  Listens on an address.

  May be used in the following contexts: tcp, http

  May be used in sections :   defaults | frontend | listen | backend
                                 no    |    yes   |   yes  |   no

  Arguments :
    <address> is the address to listen on.

  Example :
    listen www
        bind :80

  See also : "source"

reqtarpit <search> [{if | unless} <cond>] (deprecated)
  Tarpits a request.

  May be used in sections :   defaults | frontend | listen | backend
                                  no    |    yes   |   yes  |   yes
```

### Markdown

````markdown
# HAProxy documentation

## 2. Keywords

<a name="bind"></a>
<a name="2-bind"></a>
<a name="bind (Keywords)"></a>

### [`bind`](#bind)

```haproxy-syntax
bind <address>
```

Listens on an address.

**May be used in the following contexts:** tcp, http

**May be used in sections:**

| defaults | frontend | listen | backend |
| --- | --- | --- | --- |
| ✗ no | ✓ yes | ✓ yes | ✗ no |

**<span class="dkt-label dkt-label-arguments">Arguments:</span>**

- <code><span class="hl-argument">&lt;address&gt;</span></code> is the address to listen on.

**<span class="dkt-label dkt-label-example">Example:</span>**

```haproxy
listen www
    bind :80
```

**<span class="dkt-label dkt-label-seealso">See also:</span>** "source"

<a name="reqtarpit"></a>
<a name="2-reqtarpit"></a>
<a name="reqtarpit (Keywords)"></a>

### [`reqtarpit`](#reqtarpit)

```haproxy-syntax
reqtarpit <search> [{if | unless} <cond>] (deprecated)
```

Tarpits a request.

**May be used in sections:**

| defaults | frontend | listen | backend |
| --- | --- | --- | --- |
| ✗ no | ✓ yes | ✓ yes | ✓ yes |
````

### Result

#### HAProxy documentation

##### 2. Keywords

<a name="bind"></a>
<a name="2-bind"></a>
<a name="bind (Keywords)"></a>

###### [`bind`](#bind)

```haproxy-syntax
bind <address>
```

Listens on an address.

**May be used in the following contexts:** tcp, http

**May be used in sections:**

| defaults | frontend | listen | backend |
| --- | --- | --- | --- |
| ✗ no | ✓ yes | ✓ yes | ✗ no |

**<span class="dkt-label dkt-label-arguments">Arguments:</span>**

- <code><span class="hl-argument">&lt;address&gt;</span></code> is the address to listen on.

**<span class="dkt-label dkt-label-example">Example:</span>**

```haproxy
listen www
    bind :80
```

**<span class="dkt-label dkt-label-seealso">See also:</span>** "source"

<a name="reqtarpit"></a>
<a name="2-reqtarpit"></a>
<a name="reqtarpit (Keywords)"></a>

###### [`reqtarpit`](#reqtarpit)

```haproxy-syntax
reqtarpit <search> [{if | unless} <cond>] (deprecated)
```

Tarpits a request.

**May be used in sections:**

| defaults | frontend | listen | backend |
| --- | --- | --- | --- |
| ✗ no | ✓ yes | ✓ yes | ✓ yes |

<!-- site: end -->

<!-- site: widget tabs id=haproxy-usable-example frame=Result -->

### Source

```text
accept
  Usable in:  QUIC Ini|    TCP RqCon| RqSes|    HTTP Req| Res
                    X |          X  |   -  |         X |  -

  Text.
```

### Markdown

````markdown
# HAProxy documentation

<a name="accept"></a>
<a name="-accept"></a>

### [`accept`](#accept)

```haproxy-syntax
accept
```

**Usable in:**

| QUIC | TCP |  | HTTP |  |
| --- | --- | --- | --- | --- |
| Ini | RqCon | RqSes | Req | Res |
| X | X | - | X | - |

Text.
````

### Result

#### HAProxy documentation

<a name="accept"></a>
<a name="-accept"></a>

##### [`accept`](#accept)

```haproxy-syntax
accept
```

**Usable in:**

| QUIC | TCP |  | HTTP |  |
| --- | --- | --- | --- | --- |
| Ini | RqCon | RqSes | Req | Res |
| X | X | - | X | - |

Text.

<!-- site: end -->

## Anchors of a keyword

Each keyword answers to the anchors of the HTML manual, so a link written for it holds.  
They are empty `a` elements before the heading.

| Anchor                            | Example                     |
| --------------------------------- | --------------------------- |
| the name                          | `#option httpchk`           |
| the chapter, a dash, the name     | `#4.2-option httpchk`       |
| the top chapter, a dash, the name | `#4-option httpchk`         |
| the name and the chapter title    | `#option httpchk (Proxies)` |

Each start of a name has them too, so `option` leads to the first `option` keyword.  
The prefix `no` has none.  
A name of more than 4 words has none.

## Labels

The words that open a block are bold, in a `span` that the site draws as a label.  
The site writes the label in small capitals and draws a bar of its colour along the block.

| Word           | Colour of the label and the bar |
| -------------- | ------------------------------- |
| `Arguments`    | blue                            |
| `Example`      | green                           |
| `See also`     | none, bold text                 |

GitHub and the terminal show the words in bold.

## Colours

The syntax lines of a keyword and its examples are code blocks of their own languages.

| Language         | Colours                                    |
| ---------------- | ------------------------------------------ |
| `haproxy-syntax` | `[optional]`, `{choice}`, `<argument>` and `(deprecated)` |
| `haproxy`        | the comments, from `#` to the end of a line |

A bracket inside another one takes its own colour.  
`dkt cat` and the site colour them the same way.  
GitHub shows the blocks without colours.

## A keyword of several chapters

A name that several chapters define is written as a link, then the chapters in parentheses.  
The link goes to the reference of the keywords when it defines the name, else to the first chapter.  
Each chapter is a link to its own heading.

The site turns them into a menu that opens on the name.  
GitHub and the terminal show the links as they are.

<!-- site: widget tabs id=haproxy-choices-example frame=Result -->

### Source

```text
1. Introduction
---------------

A delay is set with "timeout".

2. Proxies
----------

timeout <name>
  Sets a delay.

  May be used in sections :   defaults | frontend | listen | backend
                                  yes   |    yes   |   yes  |   yes

3. Peers
--------

timeout <name>
  Sets a delay for the peers.

  May be used in sections :   defaults | frontend | listen | backend
                                  no    |    no    |   yes  |   no

4. Notes
--------

Keep "timeout" short.
```

### Markdown

````markdown
# HAProxy documentation

## 1. Introduction

A delay is set with <span data-choice>[`timeout`](#timeout-proxies) ([Proxies](#timeout-proxies), [Peers](#timeout-peers))</span>.

## 2. Proxies

<a name="timeout"></a>
<a name="2-timeout"></a>
<a name="timeout (Proxies)"></a>

### [`timeout` (Proxies)](#timeout-proxies)

```haproxy-syntax
timeout <name>
```

Sets a delay.

**May be used in sections:**

| defaults | frontend | listen | backend |
| --- | --- | --- | --- |
| ✓ yes | ✓ yes | ✓ yes | ✓ yes |

## 3. Peers

<a name="timeout"></a>
<a name="3-timeout"></a>
<a name="timeout (Peers)"></a>

### [`timeout` (Peers)](#timeout-peers)

```haproxy-syntax
timeout <name>
```

Sets a delay for the peers.

**May be used in sections:**

| defaults | frontend | listen | backend |
| --- | --- | --- | --- |
| ✗ no | ✗ no | ✓ yes | ✗ no |

## 4. Notes

Keep <span data-choice>[`timeout`](#timeout-proxies) ([Proxies](#timeout-proxies), [Peers](#timeout-peers))</span> short.
````

### Result

#### HAProxy documentation

##### 1. Introduction

A delay is set with <span data-choice>[`timeout`](#timeout-proxies) ([Proxies](#timeout-proxies), [Peers](#timeout-peers))</span>.

##### 2. Proxies

<a name="timeout"></a>
<a name="2-timeout"></a>
<a name="timeout (Proxies)"></a>

###### [`timeout` (Proxies)](#timeout-proxies)

```haproxy-syntax
timeout <name>
```

Sets a delay.

**May be used in sections:**

| defaults | frontend | listen | backend |
| --- | --- | --- | --- |
| ✓ yes | ✓ yes | ✓ yes | ✓ yes |

##### 3. Peers

<a name="timeout"></a>
<a name="3-timeout"></a>
<a name="timeout (Peers)"></a>

###### [`timeout` (Peers)](#timeout-peers)

```haproxy-syntax
timeout <name>
```

Sets a delay for the peers.

**May be used in sections:**

| defaults | frontend | listen | backend |
| --- | --- | --- | --- |
| ✗ no | ✗ no | ✓ yes | ✗ no |

##### 4. Notes

Keep <span data-choice>[`timeout`](#timeout-proxies) ([Proxies](#timeout-proxies), [Peers](#timeout-peers))</span> short.

<!-- site: end -->

## The keyword matrix

| In the text                     | In the Markdown          |
| ------------------------------- | ------------------------ |
| the matrix of the keywords      | a table                  |
| a keyword at the start of a row | a link to its definition |
| `(*)` after a keyword           | stays with it            |

<!-- site: widget tabs id=haproxy-matrix-example frame=Result -->

### Source

```text
 keyword        defaults   frontend
--------------+----------+---------
acl                 X          X
bind                -          X
```

### Markdown

```markdown
# HAProxy documentation

| keyword | defaults | frontend |
| --- | --- | --- |
| acl | X | X |
| bind | - | X |
```

### Result

#### HAProxy documentation

| keyword | defaults | frontend |
| --- | --- | --- |
| acl | X | X |
| bind | - | X |

<!-- site: end -->

## Notes

| In the text                  | In the Markdown      |
| ---------------------------- | -------------------- |
| `Note:` and its hanging text | a `NOTE` alert       |
| `Important note:`            | an `IMPORTANT` alert |
| `Warning:`                   | a `WARNING` alert    |

<!-- site: widget tabs id=haproxy-notes-example frame=Result -->

### Source

```text
Note: this is a note,
      on 2 lines.

Important note: read it twice.

Warning: this is risky.
```

### Markdown

```markdown
# HAProxy documentation

> [!NOTE]
> this is a note, on 2 lines.

> [!IMPORTANT]
> read it twice.

> [!WARNING]
> this is risky.
```

### Result

#### HAProxy documentation

> [!NOTE]
> this is a note, on 2 lines.

> [!IMPORTANT]
> read it twice.

> [!WARNING]
> this is risky.

<!-- site: end -->

## Lists and definitions

| In the text                                 | In the Markdown                        |
| ------------------------------------------- | -------------------------------------- |
| numbered items                              | a numbered list, from the first number |
| names with descriptions that line up        | a list of definitions                  |
| a line that ends with a colon before a list | a bold line                            |

What is under an item stays under it.

<!-- site: widget tabs id=haproxy-lists-example frame=Result -->

### Source

```text
The steps are :
  1. read the file
  2. parse it
  3. write the result

The methods are :
  - round robin
  - least connections
      * with a nested item

  roundrobin  Each server is used in turns.
  static-rr   Each server is used in turns.
```

### Markdown

```markdown
# HAProxy documentation

**The steps are:**

1. read the file
2. parse it
3. write the result

**The methods are:**

- round robin
- least connections

  - with a nested item

- `roundrobin` Each server is used in turns.
- `static-rr` Each server is used in turns.
```

### Result

#### HAProxy documentation

**The steps are:**

1. read the file
2. parse it
3. write the result

**The methods are:**

- round robin
- least connections

  - with a nested item

- `roundrobin` Each server is used in turns.
- `static-rr` Each server is used in turns.

<!-- site: end -->

## Tables

| In the text                  | In the Markdown    |
| ---------------------------- | ------------------ |
| a grid of borders and pipes  | a table            |
| dashes and pipes             | a table            |
| columns lined up with spaces | a table            |
| a row of dashes under the header | left out       |
| boxes joined by arrows       | a diagram          |
| a header that groups columns | names each of them |
| a cell on several lines      | joined             |

<!-- site: widget tabs id=haproxy-tables-example frame=Result -->

### Source

```text
The grid :

  +-------+---------+
  | name  | status  |
  +-------+---------+
  | linux | yes     |
  | bsd   | partial |
  +-------+---------+

The dashes and pipes :

  Keyword       | Meaning
  --------------+----------------
  bind          | Listens.
  server        | Sends traffic.

The columns :

  Name    Meaning
  http    Layer 7 mode.
  tcp     Layer 4 mode.
```

### Markdown

```markdown
# HAProxy documentation

The grid :

| name | status |
| --- | --- |
| linux | yes |
| bsd | partial |

The dashes and pipes :

| Keyword | Meaning |
| --- | --- |
| bind | Listens. |
| server | Sends traffic. |

The columns :

| Name | Meaning |
| --- | --- |
| http | Layer 7 mode. |
| tcp | Layer 4 mode. |
```

### Result

#### HAProxy documentation

The grid :

| name | status |
| --- | --- |
| linux | yes |
| bsd | partial |

The dashes and pipes :

| Keyword | Meaning |
| --- | --- |
| bind | Listens. |
| server | Sends traffic. |

The columns :

| Name | Meaning |
| --- | --- |
| http | Layer 7 mode. |
| tcp | Layer 4 mode. |

<!-- site: end -->

## Links and comments

| In the text                                                      | In the Markdown          |
| ---------------------------------------------------------------- | ------------------------ |
| a quoted keyword                                                 | a link to its heading    |
| a keyword at the start of an item or of a row of the matrix      | a link to its definition |
| an address that starts with `http`                               | a link to itself         |
| a comment that opens with a slash and a star in the first column | left out                 |

<!-- site: widget tabs id=haproxy-links-example frame=Result -->

### Source

```text
2. Keywords
-----------

The keyword "bind" is described in section 2.
See https://www.haproxy.org for more.

bind <address>
  Listens on an address.

/* This comment is left out. */

Text after the comment.
```

### Markdown

````markdown
# HAProxy documentation

## 2. Keywords

The keyword [`bind`](#bind) is described in [section 2](#2-keywords).  
See <https://www.haproxy.org> for more.

<a name="bind"></a>
<a name="2-bind"></a>
<a name="bind (Keywords)"></a>

### [`bind`](#bind)

```haproxy-syntax
bind <address>
```

Listens on an address.

Text after the comment.
````

### Result

#### HAProxy documentation

##### 2. Keywords

The keyword [`bind`](#bind) is described in [section 2](#2-keywords).  
See <https://www.haproxy.org> for more.

<a name="bind"></a>
<a name="2-bind"></a>
<a name="bind (Keywords)"></a>

###### [`bind`](#bind)

```haproxy-syntax
bind <address>
```

Listens on an address.

Text after the comment.

<!-- site: end -->

## Widgets

| In the text                                     | Widget  |
| ----------------------------------------------- | ------- |
| a long table, such as the matrix of the keywords | `table` |

See [what a conversion picks](../04-widgets/01-widgets.md#what-a-conversion-picks).

<!-- site: widget tabs id=haproxy-table-widgets -->

### Source

```text
The keywords :

  Keyword       | Meaning
  --------------+----------------
  key1         | Meaning 1.
  key2         | Meaning 2.
  key3         | Meaning 3.
  key4         | Meaning 4.
  key5         | Meaning 5.
  key6         | Meaning 6.
  key7         | Meaning 7.
  key8         | Meaning 8.
  key9         | Meaning 9.
  key10        | Meaning 10.
  key11        | Meaning 11.
```

### Markdown

```markdown
# HAProxy documentation

The keywords :

<!-- site: widget table -->

| Keyword | Meaning |
| --- | --- |
| key1         \| | Meaning 1. |
| key2         \| | Meaning 2. |
| key3         \| | Meaning 3. |
| key4         \| | Meaning 4. |
| key5         \| | Meaning 5. |
| key6         \| | Meaning 6. |
| key7         \| | Meaning 7. |
| key8         \| | Meaning 8. |
| key9         \| | Meaning 9. |
| key10        \| | Meaning 10. |
| key11        \| | Meaning 11. |

<!-- site: end -->
```

<!-- site: end -->

## Left out

- a comment that opens with a slash and a star in the first column

## Limitations

| In the text                                          | What the conversion does                      |
| ---------------------------------------------------- | --------------------------------------------- |
| a layout that is not recognised                      | preformatted text                             |
