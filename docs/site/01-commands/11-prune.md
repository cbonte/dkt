# prune

Writes what a host sends a reader from an embed build that keeps [conditions](../03-site/09-conditions.md).

```
dkt site dkt.toml -o out --render ui
dkt prune out --reader staff.json -o staff
```

| Option                 | Effect                                                         |
| ---------------------- | -------------------------------------------------------------- |
| `OUTPUT`               | the folder of a build with the theme `embed`                   |
| `--reader READER.json` | the reader, as JSON                                            |
| `-o`, `--output DEST`  | the folder written, cleared first when it holds an embed build |

The reader gives each attribute it has with its list of values.  
An attribute it lacks is absent, and an empty list is present.

```json
{"role": ["staff"], "feature": []}
```

`DEST` holds the files of `OUTPUT` that the reader may get.

| File                          | Written                                                                    |
| ----------------------------- | -------------------------------------------------------------------------- |
| a fragment                    | without the elements whose `data-dkt-if` or `data-dkt-unless` is not shown |
| `manifest.json`               | without the pages, menu entries and headings whose `if` is not shown       |
| `search.json`, `widgets.json` | without the entries whose `if` is not shown                                |
| a refused page                | none: its fragment and its style sheet are left out                        |
| a file of `files`             | only when its list is shown                                                |
| any other file                | as it is                                                                   |

Every trace goes: `data-dkt-if`, `data-dkt-unless`, every key `if`, and the tables `reader`, `conditions` and `files`.  
A site in several languages has each language pruned with its own manifest.  
The JSON files are written again, their keys in order.

A host compares its own filter with `dkt prune` on its own documentation.  
The cases of `tests/conformance/conditions` in the repository of dkt give a build, its readers and what each one gets.
