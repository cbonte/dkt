# serve

Serves a site and builds it again when a source changes.

```
dkt serve dkt.toml
dkt serve dkt.toml --address 0.0.0.0:8000
```

| Option            | Default            | Effect                                                                          |
| ----------------- | ------------------ | ------------------------------------------------------------------------------- |
| `-a`, `--address` | `127.0.0.1:8000`   | where to listen, `:0` picks a free port                                         |
| `-o`, `--output`  | a system directory | where the pages are written                                                     |
| `--render NAME`   | none               | keeps the [conditions](../03-site/09-conditions.md) that `[render.NAME]` admits |

The site is built with the check of the documents, as `dkt site` does.  
The address of the site is the address the server listens on.

## Rebuild

The server looks at the files under the directory of the properties file.  
A file that is added, removed or written builds the site again.  
Hidden directories, `target` and `node_modules` are left out, and so is the output directory.

An open page reloads when the build ends.  
A page that was open when the build failed shows the error at the top, and the error goes when a build succeeds.  
A site that never built answers with the error.

## Pages

The server adds a script to each HTML page it sends.  
The files of the output directory stay as the build wrote them.

An address without its final `/` is sent to the address with it.  
A path that leaves the output directory is refused.
