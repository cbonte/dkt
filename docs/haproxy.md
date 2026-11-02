# The haproxy format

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

A `.txt` file is not a format of its own, so the `format` has to be written.
The pages of a site are listed in its properties file.
A version that has no management guide does not list one.

| Command                       | What it does                          |
| ----------------------------- | ------------------------------------- |
| `dkt convert`                 | gives the Markdown                    |
| `dkt cat`                     | shows the text on the terminal        |
| `dkt cat --section NAME`      | shows 1 keyword or 1 chapter          |
| `dkt html`                    | renders the text                      |

Each of them takes `--format haproxy`.

Each example below has 3 tabs.
`Source` is the text.
`Markdown` is what dkt reads.
`Result` is the page.

## How the text is read

The text is read in one pass.
What is not recognised stays as preformatted text.
No line is lost.

HAProxy wraps its text at 80 columns.
A line that ends with `.`, `?`, `!`, `:`, `;` or an ellipsis stops there on purpose.
The conversion writes it as a line break, with 2 spaces at the end of the line.
The other lines join with a space.

A line that ends within 3 columns of the width only wraps.
So does a line whose next word could not have come in.
Its punctuation is where the room ran out.

## The banner and the chapters

The banner gives the title, with the version after its first word.
`Summary` gives a list of links.
A numbered title underlined with dashes is a heading, 1 level per number.
`section 2` in the text is a link to that heading.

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

A keyword and its syntax lines give a heading with the name, then the syntax as code.
A keyword defined in several chapters gets its name for the reference, then the chapter title.
The labels of a keyword keep the words of the text:

- `May be used in the following contexts`
- `May be used in sections`
- `Usable in`
- `Arguments`
- `Example` and `Examples`
- `See also`

`May be used in sections` and `Usable in` are tables.
`yes` and `no` keep their word, after a sign: `✓` and `✗`.
Any other mark stays as the text writes it.
A group written once above its places stays a row on top.
`See also` becomes a line.
A keyword marked `(deprecated)` gets a warning that says `(deprecated)`.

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

### [`bind`](#bind)

```text
bind <address>
```

Listens on an address.

**May be used in the following contexts:** tcp, http

**May be used in sections:**

| defaults | frontend | listen | backend |
| --- | --- | --- | --- |
| ✗ no | ✓ yes | ✓ yes | ✗ no |

**Arguments:**

- `<address>` is the address to listen on.

**Example:**

```text
listen www
    bind :80
```

**See also:** "source"

### [`reqtarpit`](#reqtarpit)

```text
reqtarpit <search> [{if | unless} <cond>] (deprecated)
```

> [!WARNING]
> (deprecated)

Tarpits a request.

**May be used in sections:**

| defaults | frontend | listen | backend |
| --- | --- | --- | --- |
| ✗ no | ✓ yes | ✓ yes | ✓ yes |
````

### Result

#### HAProxy documentation

##### 2. Keywords

###### [`bind`](#bind)

```text
bind <address>
```

Listens on an address.

**May be used in the following contexts:** tcp, http

**May be used in sections:**

| defaults | frontend | listen | backend |
| --- | --- | --- | --- |
| ✗ no | ✓ yes | ✓ yes | ✗ no |

**Arguments:**

- `<address>` is the address to listen on.

**Example:**

```text
listen www
    bind :80
```

**See also:** "source"

###### [`reqtarpit`](#reqtarpit)

```text
reqtarpit <search> [{if | unless} <cond>] (deprecated)
```

> [!WARNING]
> (deprecated)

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

### [`accept`](#accept)

```text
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

##### [`accept`](#accept)

```text
accept
```

**Usable in:**

| QUIC | TCP |  | HTTP |  |
| --- | --- | --- | --- | --- |
| Ini | RqCon | RqSes | Req | Res |
| X | X | - | X | - |

Text.

<!-- site: end -->

## The keyword matrix

The matrix of the keywords is a table.
A keyword at the start of a row is a link to its definition.
`(*)` after a keyword stays with it.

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

`Note:` and its hanging text give an alert.
`Important note:` and `Warning:` give an alert of their kind.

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

A list is a list.
What is under an item stays under it.
Numbered items give a numbered list, from the first number.
Names with descriptions that line up give a list of definitions.
A line that ends with a colon before a list is a bold line.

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

A table drawn as a grid of borders and pipes is a table.
A table drawn with dashes and pipes is a table.
Columns lined up with spaces are a table.
A header that groups columns names each of them.
A cell on several lines is joined.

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

A quoted keyword is a link to its heading.
A keyword at the start of an item, or of a row of the keyword matrix, is a link to its definition.
An address that starts with `http` is a link to itself.
A comment that opens with a slash and a star in the first column is left out.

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

### [`bind`](#bind)

```text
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

###### [`bind`](#bind)

```text
bind <address>
```

Listens on an address.

Text after the comment.

<!-- site: end -->

## Left out

- a comment that opens with a slash and a star in the first column

## Limitations

| In the text                                          | What the conversion does                      |
| ---------------------------------------------------- | --------------------------------------------- |
| a layout that is not recognised                      | preformatted text                             |
| aligned columns with a row of dashes under the header | the row of dashes stays a row                |
| a drawing of boxes with arrows                       | may be read as a table                        |
