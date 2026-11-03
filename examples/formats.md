# Format examples

A site mixes documents of several formats. Each one is converted to Markdown when the site is built,
so the pages look alike and the same search, menus and widgets apply.

The properties file does not change from one format to another. The extension gives the format of a
`.md`, `.rst` or `.adoc` file, and any other file names it with `format`.

```
[[page]]
src = "guide/api.rst"

[[page]]
src = "guide/intro.adoc"

[[page]]
src = "haproxy/configuration.txt"
format = "haproxy"
```

## The formats

<!-- site: widget tabs id=formats -->

### Markdown

The format of this page. It stays as GitHub shows it, with the notes of the site in comments.

```
# A page

A [link](other.md) to another document, a table and an alert.

> [!NOTE]
> The page reads the same on GitHub.
```

### reStructuredText

Read as Sphinx documents are. Tables, definition lists, footnotes, substitutions, options, included
files and the common directives all come out as Markdown.

```
Options
-------

-v, --verbose   Print what is done.

draw
    Put a component on a page.
```

The page of [the rst format](../docs/rst.md) has a full example.

### AsciiDoc

Read as Asciidoctor documents are. Attributes, conditions, tables, admonitions and included files
all come out as Markdown.

```
= Guide

NOTE: Read the next part.

* one
* two
```

The page of [the asciidoc format](../docs/asciidoc.md) has a full example.

### OpenAPI

Read as a reference page. The operations, their parameters, their bodies and their responses are
sections and tables, and the schemas are tables of properties.

```
openapi: 3.0.3
info:
  title: Pets
  version: 1.0.0
paths: {}
```

The page of [the openapi format](../docs/openapi.md) has a full example.

### HAProxy

The documentation text of HAProxy, which has no markup of its own. The sections, the keywords, the
tables drawn with characters and the examples are read from the layout of the text.

```
balance <algorithm> [ <arguments> ]
  Define the load balancing algorithm to be used in a backend.

  Arguments :
    <algorithm> is the algorithm used to select a server.
```

The page of [the haproxy format](../docs/haproxy.md) has a full example. The [HAProxy
demo](https://cbonte.github.io/dkt/demos/haproxy/) builds 20 versions of it.

<!-- site: end -->

## Before it is served

The converters are also commands, so a document can be checked before it is served.

```
dkt convert guide/api.rst
dkt html --format haproxy configuration.txt
```

See [the rst format](../docs/rst.md) and [the haproxy format](../docs/haproxy.md).
