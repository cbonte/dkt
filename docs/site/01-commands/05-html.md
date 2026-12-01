# html

Renders a document as HTML, as a body or as a page set in a template.  
The document is Markdown, reStructuredText or a documentation text of HAProxy.

```
dkt html README.md                          # the body, on stdout
dkt html guide.md -o guide.html             # the body, in a file
dkt html guide.md --template page.html      # a page
dkt html guide.md --template page.html --set site=Recipes
dkt html api.rst                            # reStructuredText, from the extension
dkt html --format haproxy configuration.txt # a format that the extension does not give
```

The body is what CommonMark and the GitHub extensions give: tables, task lists, strikethrough, footnotes, alerts and raw HTML.  
A metadata block at the top of the file is left out.

Every heading carries the anchor GitHub gives it, duplicates numbered the same way, so a link written for GitHub holds on the page.  
Every heading below the title is a link to itself.  
A table is in a `div` with the class `table-wrap`, so that a wide table scrolls.  
An alert becomes a `blockquote` with the class `markdown-alert-note`, `markdown-alert-tip`, `markdown-alert-important`, `markdown-alert-warning` or `markdown-alert-caution`.  
A first line of the alert wholly in bold is its title, a paragraph with the class `markdown-alert-title` that keeps its bold.  
An alert without such a line has no title.  
The style shows the icon of the kind of the alert in a column on its left.

## Formats

| Format     | Extension      | The document is                                                        |
| ---------- | -------------- | ---------------------------------------------------------------------- |
| `markdown` | `.md`          | Markdown, the default for the standard input                           |
| `rst`      | `.rst`         | [reStructuredText](../02-formats/02-rst.md), as Sphinx documents are   |
| `asciidoc` | `.adoc`        | [AsciiDoc](../02-formats/03-asciidoc.md), as Asciidoctor documents are |
| `openapi`  | `openapi.yaml` | an [OpenAPI description](../02-formats/04-openapi.md), in YAML or JSON |
| `haproxy`  | none           | a [documentation text of HAProxy](../02-formats/05-haproxy.md)         |

`--format` names the format.  
A file whose extension is not `.md`, `.rst` or `.adoc` needs it, a `.txt` file included, and so does the format `haproxy`.  
A file named `openapi.yaml`, `openapi.json` or `swagger.json` does not.  
Every other part of this page, the anchors, the diagrams and the template, works the same for each format, since each one is read as Markdown first.

## Template

The template is a Jinja file.  
Another file it extends or includes is looked up next to it.  
The content is HTML already, so it is not escaped, and everything else is.

| Name               | Value                                                      |
| ------------------ | ---------------------------------------------------------- |
| `page.title`       | text of the first level one heading, or nothing            |
| `page.description` | text of the paragraph that directly follows it, or nothing |
| `page.content`     | the body                                                   |
| `page.headings`    | each heading, as `level`, `id` and `text`                  |
| `page.nav_title`   | the short title from a `page` annotation, or nothing       |
| `page.weight`      | the position from a `page` annotation, or nothing          |
| `page.hidden`      | true when a `page` annotation says `hide`                  |
| `page.path`        | the path the document was read from, empty for stdin       |
| `vars.KEY`         | the value given with `--set KEY=VALUE`                     |

```
<title>{{ page.title }} - {{ vars.site }}</title>
<nav>{% for h in page.headings if h.level == 2 %}<a href="#{{ h.id }}">{{ h.text }}</a>{% endfor %}</nav>
{{ page.content }}
```

| Option                | Effect                                                    |
| --------------------- | --------------------------------------------------------- |
| `--template FILE`     | set the page in this template instead of writing the body |
| `--set KEY=VALUE`     | a variable for the template, repeatable                   |
| `-o`, `--output FILE` | write to this file instead of stdout                      |
| `--render NAME`       | keep the conditional blocks that `[render.NAME]` admits   |

Without a file, or for `-`, `dkt html` reads stdin.  
An address that starts with `http://` or `https://` is read as a file is.

## Diagrams

A fenced block whose language is `diagram` is drawn as an SVG figure.  
The block stays text on GitHub and in the terminal, and the figure holds that text for readers who cannot see the drawing.

````
```diagram
cmd arg
| --- |
  a _/
```
````

The dashes, bars, pluses, slashes, underscores, equal signs, colons and angle brackets that draw lines become strokes and arrow heads.  
A bar in the middle of a word, a dash between letters and an underscore in a name stay text.  
An underscore and the slashes that follow it are one stroke, and a stroke that rises to a span of dashes between 2 bars, or to a run of dashes, ends at the middle of that span.  
A backtick under a bar, or under the end of a span, followed by a dash is the foot of a line that turns right toward a label, and a row of `<--->` is a double arrow for each span of the text above it.  
The strokes and the text take the colour of the text of the page.

A fenced block whose language is `mermaid` is drawn as an SVG figure too.  
It holds a flowchart, a sequence diagram, a state diagram, a class diagram or an entity-relationship diagram.  
A pie chart is drawn as a pie with a legend.  
A gantt chart is drawn as bars on a time axis.  
A block that is not drawn stays a code block.

A fenced block whose language is `dot`, `graphviz` or `gv` holds a Graphviz graph.  
It is drawn like a flowchart, with the same layout.

| In the DOT                  | In the figure               |
| --------------------------- | --------------------------- |
| `digraph`                   | edges with an arrow head    |
| `graph`                     | edges with no head          |
| `rankdir`                   | the direction               |
| a `cluster` subgraph        | a box titled by its `label` |
| `label` of a node           | its text                    |
| `shape` of a node           | its shape                   |
| `label` of an edge          | a pill on the edge          |
| `style=dashed` and `dotted` | a dotted edge               |
| `style=bold`                | a thick edge                |
| `style=invis`               | no edge                     |
| `dir` and `arrowhead`       | the heads of the edge       |

A shape that is not known is a box.  
`node [...]` and `edge [...]` set defaults.  
`a -> {b c}` makes 2 edges.  
A port after a node name is ignored.  
A graph with a `record` node or a label in HTML stays a code block.

The figure is a vector drawing made for the page:

| Part     | How it is drawn                                                                         |
| -------- | --------------------------------------------------------------------------------------- |
| Layout   | nodes in ranks along the direction of the diagram, ordered to cross as few edges as can |
| Nodes    | boxes sized by their text, in the shape that the source names                           |
| Edges    | square lines and diagonals around the nodes, with their heads and their line style      |
| Labels   | text in a tinted pill on the edge, which stops on each side of it                       |
| Text     | a sans-serif font, wrapped at `<br/>` and past a width                                  |
| Size     | the natural size, scaled down to the width of the column and never scaled up            |
| Colours  | a tint by the role of each part, over the colour of the text of the page                |
| Fallback | the layout of `dkt cat` when the vector drawing cannot draw the diagram                 |

A flowchart may hold subgraphs, nested or not.  
Each one is a titled box around its nodes, and an edge may cross its border.  
The shapes are the rectangle, the rounded box, the stadium, the circle, the double circle, the diamond, the hexagon, the subroutine, the cylinder, the flag, the parallelograms and the trapezoids.  
A link may be solid, dotted or thick, with an arrow, a circle or a cross at either end.  
A link `~~~` places its nodes and draws nothing.  
A solid link carries the main line of the flow before a dotted one.

The layout follows these rules, in the vector drawing and in the terminal:

1. Edges cross as little as the layout allows.
2. An edge takes no bend it does not need.
3. An edge starts and ends at the middle of a side, or near it when edges share the side.
4. The main path leaves a node by the side that faces the flow and arrives at the facing side of the next node. It runs straight, in line with the main path before it.
5. A side branch leaves its node by a side across the flow, on a straight line.
6. Boxes keep their shape. The boxes of one rank share their size along the flow.
7. An edge that leaves a node by one side and comes back arrives by that same side.
8. The terminal merges edges the way the vector drawing does.

The vector drawing also follows these rules:

1. Every square corner has the same radius.
2. A diagonal is 1 straight line at any angle no flatter than 75 degrees from the flow. Rounded corners may join diagonals.
3. An edge is made of square bends, or of diagonals joined by rounded corners. It never mixes a square corner with a diagonal.
4. A decision keeps its main path straight out of its vertex that faces the flow: the bottom one in a vertical diagram.
5. A decision takes diagonals only when all of its edges are diagonals.
6. A box with 2 or more targets of equal weight stands centred between them. So does a box, not a decision, with exactly 2 edges out into 2 boxes next to each other that it alone reaches, when the one off the main path leads to a branch that never joins the rest: its edges join the middle of its side to the middles of theirs.
7. Diagonals that leave a box start from 1 point: the port of its edge that runs straight, else the middle of its side.
8. A box with 2 targets of equal weight, each reached by that box alone, stands so that both diagonals end at the middles of their targets. The gap after the box grows by up to 1 port gap for that.
9. An edge alone on a side ends at the middle of that side.
10. 2 diagonals of one kind into a box, none of them straight, share the middle of its side.
11. The sources of such a pair face the ports of their target when they can. Else they stand only as far apart as their diagonals need to stay no flatter than 75 degrees.
12. 3 or more edges of one kind into a box arrive at separate points around its middle. When a diagonal would be steeper than 45 degrees or 2 heads would meet, they join 1 shared run with rounded corners instead, which ends in 1 head at the middle of the side.
13. A long edge runs straight out of the port of its source.
14. Long edges of one kind into a box end with a rounded corner and a diagonal into the side that faces the flow.
15. A box that no edge leaves takes those long edges by its sides across the flow instead, with 1 rounded corner each, when they have the room.
16. A line runs up to the border of the pill of its label.
17. A node stands inside the box of each subgraph that holds it and outside the other boxes.
18. No edge and no label comes within the gap of 2 edges of the title of a subgraph.
19. A source with a single edge into a node of another subgraph stands beside that node, its subgraph beside the other one, and its edge runs straight across.
20. The label of an edge between 2 subgraphs side by side sits in the gap between their borders.
21. The edges that leave a box as a fan are square when one of them must step, and they leave from 1 point.
22. In a drawing with square turns, a fan without labels into a box with a straight arrival takes its other arrivals square.
23. A label never bends its edge. It goes first on the run that leaves its node by a side across the flow, near the exit, before the first bend, when it fits there without touching the node, the bend, another label or another edge. Otherwise a long edge runs at the height of the port it leaves when its bends fit there, and its label slides along that run to where it fits.
24. An edge with a label that fits on neither of its runs along the flow steps once, and the label sits on that step, in the middle of the gap between the 2 nodes.
25. A self loop leaves its node by a side across the flow and comes back by that side, as a square edge with 2 corners of the common radius.
26. A label never covers a corner of its edge.
27. Of the edges out of a node that lead as far, the one with the label of the edge into the node carries on straight. The others leave by a side.
28. A branch whose edges out all lead back stands beside its parent, across the flow, when the main path stops at that parent.
29. An edge back from such a branch to its parent and the edge out to it run as 2 parallel straight lines. Both boxes grow along the flow until their labels stand apart.
30. Edges back on one side of the drawing, over spans that do not overlap, run at 1 level: the farthest one.
31. An edge alone into a side of a box that would turn twice to reach a side across the flow turns once into the side that faces the flow instead. It does so when it crosses no more edges and clears the nodes and the labels. Its label never sits on the border of a subgraph.
32. A box grows across the flow when an arrival by its facing side ends with a step narrower than the box, so that the arrival drops straight into it. The grown drawing wins when it has as many crossings and fewer turns.
33. An arrival whose last run along the flow already lies over the facing side of its box drops straight into it.
34. A source with a single edge, at an end of its rank, slides toward its target with the bend of its edge, up to its neighbour in the rank when that neighbour is a source of the same target.

Edges merge under these rules:

- Edges merge only when they are of one kind: the same colour or role, the same line, the same heads and the same direction.
- An edge with a label merges too. Its label never merges: it stays on its own part of the edge, near the exit of its node when it fits there, and always before the merge point.
- Diagonals of one kind that converge on a node outside a fan may bend with a rounded corner into one shared run along the flow, which ends in 1 head. They merge only where their diagonals are no steeper than apart.

A straight run of an edge, its corners and heads aside, is at least as long as the gap between 2 edges side by side.  
A step between 2 neighbouring ranks of nodes becomes 1 straight diagonal when that diagonal crosses no node, no label and no more edges than the step.  
The label of a diagonal sits on it, clear of the other labels and of the nodes.  
A gap between 2 ranks widens when a run needs more room.  
It then gives back the room that its routes no longer use, as long as they cross and turn no more and no head gets flatter.  
Of 2 orders of the nodes with as many crossings, the layout takes the one with fewer bends.  
Then it takes the one where the targets of each node keep the order of the source, then the smaller drawing.  
A drawing with longer edges never wins only because it keeps the order of the targets better.  
2 edges that may not merge never share a run: a shared run counts as a crossing.

A diagram keeps the direction of its source.  
Every diagram is condensed: small gaps, small padding and short lines of text.  
A node whose text takes more than 3 lines widens its lines until it holds in 3.  
A label whose text takes more than 2 lines widens its lines until it holds in 2, with lines of close lengths, when the drawing stays within the column.  
Otherwise its lines keep their condensed width and widen only past 3 lines.  
A drawing wider than the column is scaled down.

A sequence diagram draws its participants and actors, the messages with their heads, the messages to oneself, the notes, the bars of `activate` and of `+` and `-`, and the blocks `loop`, `alt`, `opt`, `par`, `critical`, `break` and `rect` with their sections.  
A class diagram draws each class in compartments for its name, its fields and its methods.  
An entity-relationship diagram draws the attributes of an entity in columns, and the cardinalities as crow's feet.

A label breaks its line at each `<br>`, `<br/>` or `<br />`, in every diagram type.  
A line breaks between words only, and a word is never cut.  
A `?`, `!`, `:` or `;` that stands alone stays on the line of the word before it.  
This holds for nodes, edges, transitions, states, notes, messages, participants, blocks, sections and tasks.

A gantt chart draws a band for every other section, a bar for each task and a diamond for each milestone.  
The name of a task sits inside its bar when it fits, else beside it.  
The ticks of the axis fall on round times, as far apart as their labels need.

| In the source                | What dkt reads                                                              |
| ---------------------------- | --------------------------------------------------------------------------- |
| `title`                      | the title over the chart                                                    |
| `dateFormat`                 | the format of the dates, `YYYY-MM-DD` when absent                           |
| `axisFormat`                 | the format of the labels of the axis, `%Y-%m-%d` when absent                |
| `section`                    | a section, whose tasks follow it                                            |
| `Name :tags, id, start, end` | a task: its tags, then its end, its start and end, or its id, start and end |
| `crit`, `done`, `active`     | the colour of the task                                                      |
| `milestone`                  | a diamond in the middle of its time                                         |
| `after a b`                  | a start at the latest end of the tasks `a` and `b`                          |
| `until a`                    | an end at the start of the task `a`                                         |
| `excludes`                   | the days that push the end of a task given by its length                    |
| `inclusiveEndDates`          | an end date that counts its whole day                                       |
| `displayMode compact`        | tasks of a section that share a row when they do not overlap                |

A task with no start begins at the end of the task before it.  
`excludes` takes `weekends`, the names of the days and dates.  
`todayMarker`, `weekday`, `tickInterval`, `includes`, `topAxis`, `click`, `accTitle` and `accDescr` are read and change nothing.  
A chart never draws the line of today, so the same source gives the same figure on any day.  
A line that is not gantt syntax, a date or a length that does not read, or a reference to an unknown task keeps the chart as a code block.

| Format           | Tokens                                                                                                               |
| ---------------- | -------------------------------------------------------------------------------------------------------------------- |
| `dateFormat`     | `YYYY`, `YY`, `M`, `MM`, `D`, `DD`, `H`, `HH`, `h`, `hh`, `m`, `mm`, `s`, `ss`, `S`, `SS`, `SSS`, `A`, `a`, `X`, `x` |
| `axisFormat`     | `%Y`, `%y`, `%m`, `%d`, `%e`, `%H`, `%I`, `%M`, `%S`, `%L`, `%p`, `%a`, `%A`, `%b`, `%B`, `%j`, `%%`                 |
| length of a task | a number and `ms`, `s`, `m`, `h`, `d`, `w`, `M` or `y`, such as `90ms`, `1.5h` or `2w`                               |

Text between brackets in a `dateFormat` is read as written.  
A date that does not follow the `dateFormat` is read as an ISO date, such as `2024-03-01` or `2024-03-01T09:30`.  
The names of the days and the months are in English.

`classDef`, `class`, `:::name` and `style` mark the nodes of a flowchart and the states of a state diagram.  
A marked node stands out in the colours of the theme, never in the colours of the source.

| In the class                   | In the figure                                           |
| ------------------------------ | ------------------------------------------------------- |
| `fill` or `stroke`             | a stronger tint, in the colour of the rank of the class |
| `stroke-width` above `1px`     | a wider border                                          |
| `color` and any other property | nothing                                                 |

Each distinct pair of `fill` and `stroke` takes a rank, in the order of the source.  
The ranks take the accent, then the colours of a step, an end, a decision and a store, then the accent again.  
2 classes with the same colours share a rank.  
A class without `fill` or `stroke` leaves its nodes as they are.  
The class `default` is left out, since it would mark every node.  
The last class of a node with colours gives its rank.

The figure holds the source in its description, and its labels are text that a search finds.  
The same source gives the same figure.

The colours of a figure come from custom properties of the page.  
Each one has a fallback that reads on a light and on a dark ground, so a figure opened alone keeps its colours.  
A theme sets them to match its own:

| Part                                      | Custom property          | Fallback |
| ----------------------------------------- | ------------------------ | -------- |
| step: any other node, participant         | `--dkt-diagram-step`     | blue     |
| end: stadium, circle, start and end state | `--dkt-diagram-terminal` | green    |
| decision: diamond, hexagon, note          | `--dkt-diagram-decision` | amber    |
| store: cylinder, block of a sequence      | `--dkt-diagram-store`    | violet   |
| subgraph, `rect` block                    | `--muted`                | slate    |
| main path, edge label, activation bar     | `--accent`               | orange   |

In a flowchart with a decision, a step that no edge leaves is an end.  
A node with a `classDef` keeps the colour of its class.

A gantt chart takes the same properties:

| Task                 | Custom property                             | Fallback |
| -------------------- | ------------------------------------------- | -------- |
| a task without a tag | `--dkt-diagram-step`                        | blue     |
| `done`               | `--dkt-muted`                               | grey     |
| `milestone`          | `--dkt-diagram-decision`                    | amber    |
| `active`             | `--dkt-diagram-store`                       | violet   |
| `crit`               | `--dkt-diagram-danger`, then `--dkt-danger` | red      |

A task with several tags takes the first of `crit`, `done`, `active` and `milestone`.
A `crit` task is red and a `done` task is grey, as Mermaid draws them, so a failure never takes the colour of a link.

A node is tinted by its shape or by its class, never by its text.  
The shapes and the labels carry the meaning, and the colours only repeat it.  
The text keeps the colour of the text of the page.

A fenced block whose language is `ansi` holds text with the escape sequences of a terminal, such as the output of `dkt cat --color always`.  
It is drawn on the dark ground of a terminal, with the 16 colours, the 256 colours and the true colours, bold, dim, italic, underlined and struck text.  
GitHub draws such a block the same way.  
The sequences that are not about the look of the text, such as the ones that move the cursor, are dropped.

## Formulas

A formula is drawn as MathML, which a browser draws with no script.

| In the Markdown     | In the page               |
| ------------------- | ------------------------- |
| `$a^2 + b^2$`       | a formula in the line     |
| `` $`a^2 + b^2`$ `` | the same, GitHub form     |
| `$$` on 2 lines     | a formula on its own line |
| a `math` code block | a formula on its own line |

A dollar sign that does not open a formula stays text.  
A formula that cannot be read stays as its text in code.  
The terminal shows the LaTeX as it is.

## Annotations

A document can carry notes for the site in HTML comments, which GitHub does not show.  
A comment is an annotation when it starts with `site:` and a kind.  
The kind sets what it applies to.

| Kind               | Applies to                       | Keys and flags                                                                                                                                                      |
| ------------------ | -------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `page`             | the page, wherever it is written | `title`, `description`, `nav-title`, `weight`, `template`, `data-NAME`, `if`, `labels` and `width` for Confluence, flags `hide`, `no-search`, `slides` and `folder` |
| `figure`           | the place where it is written    | `src`, `dark`, `alt`, `caption`, `title`                                                                                                                            |
| `replace` to `end` | the blocks between them          | the keys of `figure`, and the blocks give way to its figure                                                                                                         |
| `alias`            | the section it is written in     | `words`, the words that find the section in a search                                                                                                                |
| `widget` to `end`  | the blocks between them          | the name of a [widget](../04-widgets/01-widgets.md), `id`, and `answer` for a quiz                                                                                  |
| `light`            | the step of a scene it is in     | the ids of the parts that the step lights, `-id` to turn one off, `-*` to turn all off                                                                              |
| `if` to `end if`   | the blocks between them          | the names of the [conditions](../03-site/09-conditions.md) a reader needs to see them                                                                               |

```
<!-- site: page title="The tour" nav-title="Tour" weight=2 -->

<!-- site: figure src=img/a-light.png dark=img/a-dark.png alt="A screen" caption="A screen" -->

<!-- site: alias words="no-lint base-url" -->

<!-- site: replace src=img/b-light.png alt="The same screen" -->
the screen as text, which GitHub shows
<!-- site: end -->
```

A `page` annotation wins over what the text gives: the title is the first level one heading until a `page` annotation sets another, and the same goes for the description.  
A value with spaces goes in double quotes.  
The flag `folder` makes the `index.md` of a folder a [folder](../03-site/01-properties.md#folders), which has a title and no page.

`dkt lint` reports an annotation that does not hold: an unknown kind, widget or key, a missing `src`, an `alias` with no words, a weight that is not a number, an `end` with no `replace`, a `replace` never closed, a `light` outside a scene, a condition that does not hold.  
A comment that does not start with `site:` is left alone.
