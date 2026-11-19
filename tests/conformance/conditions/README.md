# Conformance cases of the reader conditions

Each case is a small site with conditions, its embed build, some readers and what each reader gets.  
A host that filters the output of dkt for its readers runs the cases to check its own filter, in any language.

## Layout

| Path                     | Holds                                                             |
| ------------------------ | ----------------------------------------------------------------- |
| `NN-name/site/`          | the source: `dkt.toml` and its documents                          |
| `NN-name/output/`        | the build of `site/` with the theme `embed` and the render `host` |
| `NN-name/readers/R.json` | a reader: each attribute it has with its list of values           |
| `NN-name/expected/R/`    | what a host sends the reader `R`: the build pruned for it         |

The build is the output of this command, run in the folder of the case.

```
dkt site site/dkt.toml -o OUT --render host
```

`output/` and `expected/` hold the files that carry content.  
The style sheets and the scripts of the theme at the root of the output, such as `dkt.css` and `widgets.js`, are left out.  
The JSON files of `expected/` are written with their keys in order.  
dkt compares its own pruning with `expected/` byte for byte.

A host compares by meaning, since its HTML and JSON writers differ from those of dkt:

| File                                           | Compared as                                                                  |
| ---------------------------------------------- | ---------------------------------------------------------------------------- |
| `manifest.json`, `search.json`, `widgets.json` | JSON values, the order of keys left aside                                    |
| a fragment                                     | HTML trees, the order of attributes, the quotes and the entities left aside  |
| `fragment.css` and the assets                  | bytes                                                                        |
| the list of files                              | names: a file of `expected/R/` the host does not send, or the reverse, fails |

## The cases

| Case             | Covers                                                                                                                                                                 |
| ---------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `01-truth-table` | true, false and unknown under `and`, `or` and `not`, `!=` and `in`, the empty set against an absent attribute                                                          |
| `02-unless`      | `data-dkt-unless` against true, false and unknown, a page with conditions in a list of a section and in the menu                                                       |
| `03-sections`    | nested blocks, a section with conditions, a page with conditions with its search entries and its headings, a file cited only under conditions, a widget inside a block |
| `04-cited`       | files cited with no `[[asset]]` entry: under a block, under a page with conditions, under a condition the render drops, public and under a block, cited by no page     |

## Run them against a host

For each case and each reader:

1. Take the files of `output/`.
2. Prune them as the host does for the reader of `readers/R.json`.
3. Compare the result with `expected/R/`, file by file.

A reader file maps an attribute to its list of values.  
An attribute it lacks is absent, and an empty list is present.

```json
{"qtier": ["qgold"], "qarea": []}
```

No file of `expected/` holds `dkt-if`, `dkt-unless`, `"conditions"`, `"reader"` or `"files"`.  
No file of `expected/` holds a name of a condition, of an attribute or a value that `site/dkt.toml` declares.  
A host checks the same of what it sends.

## Run them against dkt

`cargo test --test conformance_conditions` builds each case with the current dkt, compares the build with `output/`, and compares `dkt prune` for each reader with `expected/`.  
A change of dkt that changes an output changes the case in the same commit.
