# The asciidoc format

A document written in AsciiDoc, as Asciidoctor documents are, is read as Markdown by every command
that takes a format: `dkt html guide.adoc`, or a page of a site with `format = "asciidoc"`, which
the extensions `.adoc`, `.asciidoc` and `.asc` give.

```
[[page]]
src = "guide/index.adoc"
title = "Guide"
section = "guide"
```

The text is read as blocks. What has no counterpart in Markdown, a line that steers a builder, is
left out.

## Document and sections

| In the text                                                  | In the Markdown                                         |
| ------------------------------------------------------------ | ------------------------------------------------------- |
| `= Title`                                                    | the title of the document                               |
| the author line and the revision line under the title        | left out                                                |
| `==` to `======`                                             | a heading, one level per `=`                            |
| `[[id]]` or `[#id]` before a title                           | the anchor that a reference leads to                    |
| `//` and `////`                                              | left out                                                |
| `<<<` and `toc::[]`                                          | left out                                                |
| `'''` and `---`                                              | a rule                                                  |

## Attributes and conditions

| In the text                                                  | In the Markdown                                         |
| ------------------------------------------------------------ | ------------------------------------------------------- |
| `:name: value` and `:name!:`                                 | sets or unsets the attribute from that line on          |
| `{name}`                                                     | the value of the attribute, where the text uses it      |
| `{nbsp}`, `{plus}`, `{amp}` and the other built in names     | the character that they stand for                       |
| `ifdef::name[]`, `ifndef::name[]` and `endif::[]`            | the lines that the attributes keep                      |
| `ifdef::name[text]`                                          | the text, when the attribute is set                     |

## Inline text

| In the text                                                  | In the Markdown                                         |
| ------------------------------------------------------------ | ------------------------------------------------------- |
| `*strong*`, `**strong**`                                     | `**strong**`                                            |
| `_emphasis_`, `__emphasis__`                                 | `*emphasis*`                                            |
| `` `code` `` and `` `+literal+` ``                           | code                                                    |
| `#mark#`                                                     | a `mark` element                                        |
| `^sup^` and `~sub~`                                          | `sup` and `sub` elements                                |
| `[.line-through]#text#`                                      | a strike through                                        |
| `+` at the end of a line                                     | a hard break                                            |
| `+++html+++` and `pass:[html]`                               | the HTML as it is                                       |
| `kbd:[Ctrl+C]`                                               | keys in `kbd` elements                                  |
| `btn:[OK]`                                                   | bold text                                               |
| `menu:File[Save > Save As]`                                  | the path of the menu in bold                            |

## Links, references and notes

| In the text                                                  | In the Markdown                                         |
| ------------------------------------------------------------ | ------------------------------------------------------- |
| `https://url[text]` and a bare address                       | a link                                                  |
| `link:path[text]` and `mailto:address[text]`                 | a link                                                  |
| `<<id>>`, `<<id,text>>` and `xref:id[text]`                  | a link to the title or to the anchor                    |
| a reference to a file, `xref:other.adoc[text]`               | a link to the same name ending in `.md`                 |
| `footnote:[text]` and `footnote:name[text]`                  | a numbered footnote, written at the end                 |
| `image:file[alt]`                                            | an image                                                |
| `[[id]]` in a line of text                                   | an anchor                                               |

## Blocks

| In the text                                                  | In the Markdown                                         |
| ------------------------------------------------------------ | ------------------------------------------------------- |
| `[source,lang]` and `----`                                   | a code block with its language                          |
| `....`, `[literal]` and an indented paragraph                | a code block                                            |
| `NOTE:`, `TIP:`, `IMPORTANT:`, `WARNING:` and `CAUTION:`     | an alert of the matching kind                           |
| `[NOTE]` and the other kinds, on `====` or `--`              | the same, around the lines of the block                 |
| `[quote, author, source]` and `____`                         | a quote, with the author after it                       |
| `[verse]`                                                    | lines that keep their breaks                            |
| `====` and `****`                                            | a quote, with its title in bold                         |
| `--`                                                         | its content                                             |
| `++++`                                                       | the HTML as it is                                       |
| `.Title` before a block                                      | the title in bold above the block                       |
| `image::file[alt]`                                           | an image, with the block title as its title             |

## Lists

| In the text                                                  | In the Markdown                                         |
| ------------------------------------------------------------ | ------------------------------------------------------- |
| items with `*` or `-`, nested by repeating the marker        | a list, nested                                          |
| items with `.` or `1.`                                       | a numbered list, from the number of the first item      |
| `* [x]` and `* [ ]`                                          | a task                                                  |
| `term:: text`, and `:::` for a deeper level                  | a list with the term in bold                            |
| `+` alone between 2 lines                                    | the block that follows belongs to the item              |

A marker that differs from the one of the list, ordered or not, opens a list inside the last item,
as Asciidoctor does. A paragraph between 2 lists keeps them apart.

## Tables

`|===` opens a table. `cols` gives the number of columns, `options="header"` or `%header` the header
row, and a blank line under the first row also makes it the header. A cell that starts with `N+|`
spans N columns, and the Markdown table gets empty cells for the ones it covers. A table with no
header gets an empty one, as Markdown asks for a header row. `,===` and `:===` read a row per line,
separated by commas or colons.

## Included files

`include::file[]` takes the text of the file, found next to the document. The options are `lines`
with ranges such as `1..5;8`, `tag` and `tags` with the regions that `// tag::name[]` marks, and
`leveloffset`. A file that cannot be read leaves the line as it was written. The files are looked
for next to the document, so `dkt html` and `dkt convert` take the folder of their file, and `dkt
site` the folder of each page.

## Anchors

The anchors are the ones GitHub gives, so 2 headings with the same text get the numbers that a page
gives them. A check that stops on repeated headings is turned off for such a site with `[lint]` and
`disable = ["heading-dup"]`.

## Limitations

| In the text                                                  | What the conversion does                                 |
| ------------------------------------------------------------ | -------------------------------------------------------- |
| an attribute whose value goes on over several lines          | the first line only, with its `\`                        |
| `ifeval`                                                     | the content is kept, whatever the test says              |
| `subs` on a block                                            | not read, a listing is never changed                     |
| `[%hardbreaks]`                                              | not read, the lines join as in a paragraph               |
| a cell with the style `a`                                    | its text on one line, with no list or block inside       |
| a table inside a table                                       | not read                                                 |
| `[horizontal]` and the other styles of a description list    | a list of bold terms                                     |
| `video::`, `audio::` and `stem:[]`                           | the text as written                                      |
| a title before a section                                     | left out                                                 |
| a reference to an id that no title or anchor holds           | a link to that id on the page                            |
| the roles of a block, `[.lead]`                              | left out                                                 |

The conversion reads the text of a document, not the project around it. It does not run Asciidoctor,
so an extension adds nothing, and the attributes that a build passes on its command line are not
set.
