# Conditions

A block, a page or a section can be shown only to some readers.

A render of the build says which conditions may appear at all.  
Without a render, only what has no condition is built.  
What a render admits keeps its conditions in the output, and the host that serves the output removes what each reader may not see.

## Declare them

The properties file declares the attributes of a reader, the conditions and the renders.

```toml
[reader]
role = ["customer", "staff", "superuser"]
account = "*"
feature = "*"

[conditions]
admin = { if = "role = staff or role = superuser" }
beta = { if = "feature = beta" }

[render.ui]
conditions = ["*"]

[render.confluence]
conditions = ["*"]

[render.partners]
conditions = ["beta"]
```

| Table           | Key               | Value                                                              |
| --------------- | ----------------- | ------------------------------------------------------------------ |
| `[reader]`      | an attribute name | the list of the values it allows, or `"*"` for any value           |
| `[conditions]`  | a condition name  | `if`, the expression                                               |
| `[render.NAME]` | `conditions`      | the list of the condition names it admits, or `["*"]` for all      |

A name of an attribute or of a condition is written `[a-z][a-z0-9_-]*`.  
The tables can sit in an included file, as [Properties in several files](01-properties.md#properties-in-several-files) tells.

## Write them in a document

A conditional block starts with an `if` and ends with an `end if`, each comment on a line of its own.

```markdown
<!-- site: if admin -->

Paragraphs, lists, headings, tables, code, diagrams and widgets.

<!-- site: end if -->
```

The key `if` of the `page` annotation gives the conditions of a page.

```markdown
<!-- site: page if="admin" -->
```

| Where                                          | Holds for                                            |
| ---------------------------------------------- | ---------------------------------------------------- |
| `<!-- site: if NAME -->`                       | the blocks up to the next `end if`                   |
| `if` of the `page` annotation of a page        | the page                                             |
| `if` of the `page` annotation of an `index.md` | every page of the folder and of the folders below it |

`if` lists 1 name, or several separated by spaces, which are all needed: `<!-- site: if admin beta -->`.  
A block inside another one needs the names of both.  
A section takes its conditions as it takes the data of its `index.md`.

The full list of an element is the list of the page, then those of the folders above it, outer first, then those of the blocks around it, outer first.

### What stops the build

A document names conditions and never writes an expression.

| Case                                                                | The message names                          |
| ------------------------------------------------------------------- | ------------------------------------------ |
| an expression written in a document                                 | the condition to declare in `[conditions]` |
| a name that `[conditions]` does not declare                         | the name                                   |
| an `if` without `end if`, or the reverse                            | the line                                   |
| the `h1` of a page inside a conditional block                       | the page                                   |
| an expression of `[conditions]` that does not parse                 | the condition and the position             |
| an attribute that `[reader]` lacks, or a value outside its list     | the condition                              |
| a condition without a `[reader]` table                              | the condition                              |
| a render of `--render` without its table `[render.NAME]`            | the name                                   |
| a name of the list of a render that `[conditions]` does not declare | the render and the name                    |

A condition is never inside a line, since the output keeps or removes whole blocks.  
These cases stop the build too, each with its line.

| Case                                                                           | Why                                |
| ------------------------------------------------------------------------------ | ---------------------------------- |
| an `if` and its `end if` in different blocks, such as a list item and the page | the block becomes a single element |
| an `end` of a widget that opens before the conditional block                   | the block and the widget nest      |
| a `page` annotation inside a conditional block                                 | it applies to the whole page       |
| a cut, a `slide` or a `say` inside a block, in a page of slides                | a block stays inside 1 slide       |

`dkt lint` checks the conditions of every page, whatever the render.  
With a `dkt.toml` in the working folder, it checks that each name is declared.

## Expressions

```
expr := or
or   := and ("or" and)*
and  := not ("and" not)*
not  := "not" not | atom
atom := "(" expr ")" | ATTR "=" VAL | ATTR "!=" VAL | ATTR "in" "(" VAL ("," VAL)* ")"
ATTR := [a-z][a-z0-9_-]*
VAL  := [A-Za-z0-9_.:-]+ | a string between double quotes
```

The keywords `or`, `and`, `not` and `in` are written in lower case.

## Evaluation

A reader is a map from an attribute to a set of values.  
An attribute may be absent.  
An attribute with an empty set is present.

| Atom            | Attribute present                   | Attribute absent |
| --------------- | ----------------------------------- | ---------------- |
| `a = v`         | true when `v` is in the set         | unknown          |
| `a != v`        | true when `v` is not in the set     | unknown          |
| `a in (v1, v2)` | true when one of them is in the set | unknown          |

| Operator | Value                                                            |
| -------- | ---------------------------------------------------------------- |
| `not`    | true and false swap, unknown stays unknown                       |
| `and`    | false if any is false, else unknown if any is unknown, else true |
| `or`     | true if any is true, else unknown if any is unknown, else false  |

A condition is shown when it is true.  
Unknown hides.  
A list of names is shown when every name is true.  
`data-dkt-unless` with a list is shown when at least 1 name is not true.  
It is the exact complement of `data-dkt-if` with the same list.

## Renders

`--render NAME` names the render of an output.

| Command                         | Without `--render`               | With `--render NAME`                                    |
| ------------------------------- | -------------------------------- | ------------------------------------------------------- |
| `dkt site` and `dkt serve`      | removes every conditional block  | keeps what `[render.NAME]` admits, removes the rest     |
| every `dkt confluence` command  | removes every conditional block  | keeps what `[render.NAME]` admits, removes the rest     |
| `dkt convert`, for every target | keeps every conditional block    | keeps what `[render.NAME]` admits, removes the rest     |
| `dkt html` and `dkt cat`        | keep every conditional block     | keep what `[render.NAME]` admits, remove the rest       |

`dkt convert`, `dkt html` and `dkt cat` read `[render.NAME]` in the `dkt.toml` of the folder of the document, or of the nearest folder above it.

| Render                        | Admits                                       |
| ----------------------------- | -------------------------------------------- |
| none                          | nothing: only what has no condition is built |
| a render without `conditions` | nothing                                      |
| `conditions = ["*"]`          | every condition                              |
| `conditions = ["beta"]`       | the conditions it names                      |

A block, a page or a section is admitted when the render admits every name of its full list.

What is not admitted is removed at build from every output.

| Output                                                 | Without what is not admitted              |
| ------------------------------------------------------ | ----------------------------------------- |
| the pages and the fragments                            | the blocks and the pages                  |
| the menu, the lists of pages, the pager                | the pages and the sections                |
| the headings of a page and the search index            | the headings and the entries              |
| `widgets.json`                                         | the widgets and the pages                 |
| `llms.txt`, `llms-full.txt`, the Markdown of each page | the blocks and the pages                  |
| the assets and the cited files                         | the files that only removed content cites |
| a link to a removed page                               | its text alone, with no condition         |

### Files

A file that a page cites follows the content that cites it, a [cited file](01-properties.md#cited-files) as well as a file of an `[[asset]]` directory.

| Citations of the file                    | Without a render | With a render                                                  |
| ---------------------------------------- | ---------------- | -------------------------------------------------------------- |
| 1 or more outside any condition          | written          | written, for every reader                                      |
| only under conditions                    | not written      | written when the render keeps 1 of them, and listed in `files` |
| only under conditions the render removes | not written      | not written                                                    |

A reader who sees none of the citations of a file of `files` does not get it.  
[`dkt prune`](../01-commands/11-prune.md) leaves it out of what it writes for that reader.

## The output of what is admitted

### HTML

Every theme, `embed` included, writes the conditions of what it keeps.

| Element                               | Written as                                                                            |
| ------------------------------------- | ------------------------------------------------------------------------------------- |
| a conditional block                   | `<div data-dkt-if="admin beta">`, with its own list, nested blocks in nested elements |
| a link to a page with the list L      | `<a href="..." data-dkt-if="L">text</a><span data-dkt-unless="L">text</span>`         |
| a page of a theme with pages          | `data-dkt-if` on its `html` element                                                   |
| an entry of a menu, a list or a pager | `data-dkt-if` on the element of the entry                                             |

A template reads the list of a page, a section or a heading as `if`, the names separated by spaces.  
A template of a theme of its own writes it as `data-dkt-if` on the element that shows the entry.  
dkt adds `data-dkt-if` to a link to a page with conditions that a template wrote without it.

### The manifest of the theme embed

```json
{
  "reader": {"account": "*", "feature": "*", "role": ["customer", "staff", "superuser"]},
  "conditions": {
    "admin": {"or": [{"eq": ["role", "staff"]}, {"eq": ["role", "superuser"]}]},
    "beta": {"eq": ["feature", "beta"]}
  },
  "files": {"img/admin-panel.png": ["admin"]},
  "nav": [{"title": "Admin", "url": "/admin/", "if": ["admin"]}],
  "pages": {
    "/admin/": {"title": "Admin", "if": ["admin"], "toc": [{"level": 2, "id": "x", "title": "X", "if": ["admin", "beta"]}]}
  }
}
```

| Field        | Holds                                                                                       |
| ------------ | ------------------------------------------------------------------------------------------- |
| `reader`     | the table `[reader]`                                                                        |
| `conditions` | the conditions that the render admits, as trees, with no title and no text                  |
| `files`      | each file of the output cited under conditions only, with the list a reader needs to get it |
| `if`         | the full list of a page, an entry of the menu or a heading, absent when it is empty         |

The trees are `{"or": [...]}`, `{"and": [...]}`, `{"not": X}`, `{"eq": [a, v]}`, `{"ne": [a, v]}` and `{"in": [a, [v, ...]]}`.  
`reader` and `conditions` are written when the render admits a condition.  
`files` is written when a file is cited under conditions only.  
A path of `files` is relative to the output folder of the default language.

A file cited by a part with no condition is not in `files`.  
A file cited under several lists takes the list that all the others hold, when one does.  
Otherwise it takes every name of every list, which a reader needs all.

### The search index

The text under a conditional block forms its own entries, each with `"if"`, its full list.  
It is never merged into an entry without condition.  
Every entry of a page with conditions carries the list of the page.  
The words of an `alias` inside a block form an entry of their own.

### The text that every reader sees

The description of a page, its lede and anything a template takes from its first paragraph come from the text outside the conditional blocks.  
The files for agents hold the pages without conditions, and their text outside the blocks.  
The theme `embed` writes no files for agents.

## Prune for a reader

A host removes, for each request, what its reader may not see, then every trace of the conditions.

| Output                        | The host                                                                                        |
| ----------------------------- | ----------------------------------------------------------------------------------------------- |
| a fragment                    | removes an element whose `data-dkt-if` or `data-dkt-unless` is not shown, with all its content  |
| the manifest                  | removes a page, an entry or a heading whose `if` is not shown, with its children                |
| a page refused                | answers 404                                                                                     |
| `search.json`, `widgets.json` | removes an entry whose `if` is not shown                                                        |
| a file of `files`             | answers 404 when its list is not shown                                                          |
| what it sends                 | holds no `data-dkt-if`, no `data-dkt-unless`, no `if`, no `reader`, no `conditions`, no `files` |

Nothing else is rewritten.  
[`dkt prune`](../01-commands/11-prune.md) writes what a host sends a reader, so a host compares its own filter with it.  
The cases of `tests/conformance/conditions` in the repository of dkt give builds, readers and the outputs they expect.

### A host in Go

The conditions of the manifest read as a tree.

```go
type Reader map[string][]string

type Truth int

const (
	Unknown Truth = iota
	True
	False
)

type Cond struct {
	Or  []Cond            `json:"or"`
	And []Cond            `json:"and"`
	Not *Cond             `json:"not"`
	Eq  []string          `json:"eq"`
	Ne  []string          `json:"ne"`
	In  []json.RawMessage `json:"in"`
}

func (c Cond) Eval(r Reader) Truth {
	switch {
	case c.Not != nil:
		return map[Truth]Truth{True: False, False: True, Unknown: Unknown}[c.Not.Eval(r)]
	case c.And != nil || c.Or != nil:
		list, stop, out := c.And, False, True
		if c.Or != nil {
			list, stop, out = c.Or, True, False
		}
		for _, d := range list {
			switch d.Eval(r) {
			case stop:
				return stop
			case Unknown:
				out = Unknown
			}
		}
		return out
	}
	var attr string
	var values []string
	negate := c.Ne != nil
	switch {
	case c.Eq != nil:
		attr, values = c.Eq[0], c.Eq[1:]
	case c.Ne != nil:
		attr, values = c.Ne[0], c.Ne[1:]
	default:
		json.Unmarshal(c.In[0], &attr)
		json.Unmarshal(c.In[1], &values)
	}
	have, present := r[attr]
	if !present {
		return Unknown
	}
	found := slices.ContainsFunc(values, func(v string) bool { return slices.Contains(have, v) })
	if found != negate {
		return True
	}
	return False
}

func Shown(conds map[string]Cond, r Reader) func([]string) bool {
	return func(names []string) bool {
		for _, n := range names {
			if c, ok := conds[n]; !ok || c.Eval(r) != True {
				return false
			}
		}
		return true
	}
}
```

A fragment is pruned with `golang.org/x/net/html`.

```go
func Prune(fragment []byte, shown func([]string) bool) ([]byte, error) {
	body := &html.Node{Type: html.ElementNode, Data: "body", DataAtom: atom.Body}
	nodes, err := html.ParseFragment(bytes.NewReader(fragment), body)
	if err != nil {
		return nil, err
	}
	var out bytes.Buffer
	for _, n := range nodes {
		if n.Type == html.ElementNode && !keep(n, shown) {
			continue
		}
		prune(n, shown)
		html.Render(&out, n)
	}
	return out.Bytes(), nil
}

func prune(n *html.Node, shown func([]string) bool) {
	for c := n.FirstChild; c != nil; {
		next := c.NextSibling
		if c.Type == html.ElementNode && !keep(c, shown) {
			n.RemoveChild(c)
		} else {
			prune(c, shown)
		}
		c = next
	}
}

func keep(n *html.Node, shown func([]string) bool) bool {
	visible := true
	attrs := n.Attr[:0]
	for _, a := range n.Attr {
		switch a.Key {
		case "data-dkt-if":
			visible = visible && shown(strings.Fields(a.Val))
		case "data-dkt-unless":
			visible = visible && !shown(strings.Fields(a.Val))
		default:
			attrs = append(attrs, a)
		}
	}
	n.Attr = attrs
	return visible
}
```

The handler of the page answers 404 for a page whose `if` is not shown, and for a file of `files` whose list is not shown.  
It sends the menu, the headings and the search index without the entries that are not shown, and without the keys `if`.

The JSON files are pruned by one rule for all of them.

| A value                                                     | Becomes                                           |
| ----------------------------------------------------------- | ------------------------------------------------- |
| an object whose `if` is not shown                           | removed from the list or the object that holds it |
| an object whose `if` is shown                               | kept, without its key `if`                        |
| the keys `conditions`, `files` and `reader` of the manifest | removed                                           |

```go
// PruneJSON gives v without the objects whose "if" is not shown, and without any key "if".
// Its second result is false when v itself is not shown.
func PruneJSON(v any, shown func([]string) bool) (any, bool) {
	switch t := v.(type) {
	case map[string]any:
		if names, ok := t["if"].([]any); ok {
			list := make([]string, 0, len(names))
			for _, n := range names {
				name, _ := n.(string)
				list = append(list, name)
			}
			if !shown(list) {
				return nil, false
			}
			delete(t, "if")
		}
		for key, child := range t {
			if pruned, ok := PruneJSON(child, shown); ok {
				t[key] = pruned
			} else {
				delete(t, key)
			}
		}
		return t, true
	case []any:
		kept := make([]any, 0, len(t))
		for _, child := range t {
			if pruned, ok := PruneJSON(child, shown); ok {
				kept = append(kept, pruned)
			}
		}
		return kept, true
	}
	return v, true
}
```

The manifest, `search.json` and `widgets.json` go through `PruneJSON` once decoded with `encoding/json`.  
The host then removes the keys `conditions`, `files` and `reader` of the manifest before it encodes it.

## Confluence

| In the site                                           | In Confluence                           |
| ----------------------------------------------------- | --------------------------------------- |
| a conditional block that is admitted                  | its content, written as is              |
| a page or a section with conditions that are admitted | its content, written as is              |
| a conditional block or page without `--render`        | not published                           |
