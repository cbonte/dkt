# Development

## Build and test

```
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

`UPDATE_FIXTURES=1 cargo test` rewrites the expected outputs under `tests/fixtures` after an
intentional change.

`scripts/notice.py` rewrites `NOTICE` from the crates that the binary links.
`scripts/notice.py --check` exits 1 when `NOTICE` is stale, and runs in the CI.

## Browser tests

`scripts/e2e.sh` builds the site, serves it and runs the browser tests of the scenes player in `tests/e2e`.
It needs `npm install` in `tests/e2e` once, and a Chromium: `DKT_CHROME` names one, otherwise Playwright's own (`npx playwright install chromium`).
The tests are not part of `cargo test` or of the CI.

## Continuous integration

The checks do not run on a push to a branch. They run in 3 cases:

| Case | What runs |
| --- | --- |
| a pull request | the tests on Linux, clippy and the notice |
| a tag `v*` | the same checks, the release archive and the site |
| a manual run | the checks, or the site, from the Actions tab |

## The library

The crate also holds the parser, the block model, the terminal probe, the ANSI writer, GitHub
anchors, and a ranged syntax tree that keeps the byte range of every construct for the commands that
rewrite or locate Markdown rather than render it. Each other format is a converter to Markdown, in
`src/rst` and in `src/haproxy`, chosen by `src/format.rs`.

## What the tests hold

The formatter has 3 properties that are tested over the whole fixture corpus: formatting twice gives
the same result, the parser event stream is unchanged apart from line breaks, and no line exceeds
the width unless one unbreakable run does.

The conversion of the documentation of HAProxy is tested on a clone of its repository, when
`HAPROXY_REPO` names one. The test reads the 3 documents of every version from 1.6. It checks that
no more than 3% of the groups of 5 words of a document are lost, that every numbered chapter has its
heading, and that no heading repeats.

```
HAPROXY_REPO=../haproxy cargo test --test haproxy_docs
```

## Rendering to HTML

`dkt::page::render` returns the page for a document, and takes an optional function that sees the
target of every link and image, to point a `.md` link at the page it becomes.

## Layout of the diagrams

The vector drawing of flowcharts, and the terminal drawing where they share a rule, follow these rules.
The rules report test, `report_the_rules_on_every_diagram` in `src/mermaid/vector/chart/rules.rs`, counts how many times each diagram of the tests breaks them.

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
