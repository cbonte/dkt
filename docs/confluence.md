# dkt confluence

Exports the pages of a site to Confluence.

```
dkt confluence export dkt.toml -o confluence
```

## Export

`export` reads the site as `dkt site` does and writes the pages to a directory.  
It makes no request.

| Path            | Holds                                     |
| --------------- | ----------------------------------------- |
| `manifest.json` | the pages, their parents and their hashes |
| `pages/`        | the storage format of each page           |
| `attachments/`  | the images of each page                   |

`dkt confluence export` clears the directory first, if it made it.

| In the site                | In Confluence                       |
| -------------------------- | ----------------------------------- |
| a section                  | a page with a list of its children  |
| a page of a section        | a child of the page of the section  |
| a page outside any section | a page under the root               |
| a link to another document | a link to its page, with its anchor |
| an image of a file         | an attachment of the page           |
| a hidden page              | no page                             |

The title of a page is unique in a space.  
`export` stops when 2 pages have the same title, and the `title` of a `[[page]]` sets the one to change.

Each page has a `hash` in the manifest.  
It changes when the body or an attachment changes.

The conversion of a page is described in [convert](convert.md#confluence).
