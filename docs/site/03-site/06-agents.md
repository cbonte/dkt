# Files for agents

A site can write the files that tell an agent what it holds.

`llms = true` in `[site]` writes the files that tell an agent what the site holds.

| File                 | Holds                                                              |
| -------------------- | ------------------------------------------------------------------ |
| `llms.txt`           | the title and the description, then a link to each page by section |
| `llms-full.txt`      | the Markdown of every page, each after its address                 |
| `index.md` in a page | the Markdown of that page                                          |

The Markdown is the one the site read, so a document in another format gives its conversion.  
The annotations of the site are left out.  
A page that is hidden has no entry and no file.  
A page with [conditions](09-conditions.md) has no entry and no file, and the text of a conditional block is left out.  
The theme `embed` writes none of these files.

The links of `llms.txt` are full addresses when `base_url` has a host.  
A partial build with `--only` does not write the files.

To run dkt from a coding agent, see [Use dkt from an agent](../01-commands/12-agents.md).
