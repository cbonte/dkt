# Embed a site in an application

The theme `embed` writes a site as fragments and a manifest, so an application shows the pages inside its own layout.

## Turn it on

The built-in theme `embed`, named in `[site]`, turns it on.

```toml
[site]
theme = "embed"
base_url = "https://bakery.example.org/help"
```

`base_url` is the address where the application shows the documentation.  
The links between pages use its path, and the application serves the files of the output at that path too.  
`dkt site --base-url` replaces it for 1 build.  
The documents do not change between a site build and an embed build.

The application draws the frame: the header, the menu, the footer, the routes and the access rules.  
dkt gives the content of each page, the menu as data, the search index, a scoped style and scripts that start on an element.

## The output

The output keeps the paths of a site build.

| File                                      | Holds                                                                     |
| ----------------------------------------- | ------------------------------------------------------------------------- |
| `PATH/fragment.html`                      | the fragment of the page at `PATH`, and `fragment.html` for the home page |
| `PATH/fragment.css`                       | the styles that the markup of the page carried, for a page that has some  |
| `manifest.json`                           | the site, its menu, its pages and the files they load                     |
| `search.json`                             | the search index, in the format of a site build                           |
| `dkt.css`                                 | the style of the content, inside `.dkt` and the cascade layer `dkt`       |
| `scenes.css`                              | the style of the scenes, for the pages that hold one                      |
| `sound.css`                               | the style of the sound controls, for the pages that play a sound          |
| `widgets.js`                              | the script that every page loads, with `dkt.mount` and `dkt.unmount`      |
| the other scripts                         | the widgets, the slides, the sound and the scenes, loaded when needed     |
| the assets, the cited files and the clips | at the paths of a site build                                              |

The output holds no `index.html`.  
A request for a folder, such as `/help/knead/`, finds no file, so the application answers it with its own page.  
No file or folder of the output starts with `_` or `.`, so a tool that embeds a folder takes it whole.  
A file of `static` or of an asset with such a name, or named `index.html`, stays out.  
A [cited file](01-properties.md#cited-files) with such a name stops the build.  
The files that a page cites only under conditions are listed in `files` of the manifest, as [Conditions](09-conditions.md#files) tells.

A site with `languages` writes the same files below each language code, as a site build does.  
The theme `embed` writes no `llms.txt`, no `llms-full.txt` and no Markdown of a page, even with `llms = true`.

## A fragment

```html
<div class="dkt" lang="en" data-dkt-page="/knead/">
<h1 id="knead">Knead</h1>
<p>Knead the dough on a floured board.</p>
</div>
```

A fragment holds the content of the page, with its title as `h1`.  
It has no `html`, `head`, header, menu or footer.  
`data-dkt-page` is the path of the page below `base_url`.

A fragment holds no script that a browser runs, since an application that inserts it with `innerHTML` runs none.  
It holds data blocks, such as `<script type="application/json">`, which the scripts of dkt read.  
The words of the interface in a language other than English are one of them.

A fragment holds no `<style>` element and no `style` attribute, so it shows under a content security policy with `style-src 'self'`.  
The rules of the diagrams and of the terminal snapshots are in `dkt.css`.  
The other styles of a page, such as the style of a figure or the colours of highlighted code, go to `PATH/fragment.css`.  
A `style` attribute becomes a class `dkt-st-` with its rule in the layer `dkt-inline`, which wins over the layer `dkt` as the attribute did.  
`data-dkt-css` on the fragment names this file, and `dkt.mount` loads it.  
The scripts of dkt set their styles through the style of an element, which such a policy allows.

## The manifest

```json
{
  "version": 1,
  "site": {"title": "Bakery help", "lang": "en", "languages": ["en", "fr"], "base_url": "https://bakery.example.org/help"},
  "assets": {"css": ["dkt.css"], "js": ["widgets.js"]},
  "nav": [
    {"title": "Get started", "url": "/start/", "children": [
      {"title": "Knead", "url": "/start/knead/"}
    ]}
  ],
  "pages": {
    "/start/knead/": {
      "title": "Knead",
      "description": "Knead the dough on a floured board.",
      "fragment": "start/knead/fragment.html",
      "lang": "en",
      "toc": [{"level": 2, "id": "ingredients", "title": "Ingredients"}],
      "alternates": {"fr": "/fr/start/knead/"},
      "assets": {"css": [], "js": []}
    }
  }
}
```

| Field         | Holds                                                                                        |
| ------------- | -------------------------------------------------------------------------------------------- |
| `version`     | the version of the shape of the manifest                                                     |
| `site`        | the title, the language of the build, the languages of the site and `base_url`               |
| `assets`      | the files that every page loads                                                              |
| `nav`         | the menu of the site in its order, a section with the tree of its pages as `children`        |
| `pages`       | each page by its path below `base_url`                                                       |
| `fragment`    | the file of the fragment, relative to the output folder                                      |
| `lang`        | the language of the text, the default one for a page not translated yet                      |
| `toc`         | the headings below the title, the headings of tabs left out                                  |
| `alternates`  | the path of the same page in each other language, below the `base_url` of the default one    |
| page `assets` | the files that only this page needs, which `dkt.mount` loads by itself when they are missing |
| `if`          | the conditions a reader needs to see a page, a menu entry or a heading                       |
| `reader`      | the attributes of a reader, in a build that keeps conditions                                 |
| `conditions`  | the conditions that the render admits, as trees                                              |
| `files`       | the files cited under conditions only, each with the conditions a reader needs               |

A page holds the pages below it as `children`.  
A [folder](01-properties.md#folders) is an entry of `nav` without `url`, with the pages below it as `children`, and `pages` has no entry for it.  
The paths of files are relative to the folder of the manifest.  
The fields `if`, `reader`, `conditions` and `files` come with [conditions](09-conditions.md), which the host prunes for each reader before it sends anything.

## The style

`dkt.css` styles the content and nothing else.

| Rule                           | Effect                                                                               |
| ------------------------------ | ------------------------------------------------------------------------------------ |
| every selector inside `.dkt`   | the elements of the application keep their style                                     |
| the cascade layer `dkt`        | a rule of the application wins over a rule of dkt, whatever its weight               |
| the cascade layer `dkt-inline` | the styles of the markup of a page, after `dkt` and before the application           |
| `html.dkt-presenting`          | the only rule outside `.dkt`: it stops the page scrolling while slides are presented |

A rule of the application on an element, such as `h1` or `a`, applies inside the content too, since it wins over the layer.  
An application that keeps its rules out of the content writes them on its own frame, such as `header h1`, or adds `:not(.dkt *)`.

The content reads only the variables `--dkt-*`.  
The application sets them on `.dkt` or on an element above it.

| Variable        | Use                    | Default                            |
| --------------- | ---------------------- | ---------------------------------- |
| `--dkt-fg`      | text                   | `CanvasText`                       |
| `--dkt-bg`      | background             | `Canvas`                           |
| `--dkt-muted`   | secondary text         | `GrayText`                         |
| `--dkt-line`    | rules and borders      | a mix of `CanvasText` and `Canvas` |
| `--dkt-surface` | code, tables, boxes    | a mix of `CanvasText` and `Canvas` |
| `--dkt-accent`  | links, marks, diagrams | `LinkText`                         |
| `--dkt-font`    | text font              | `inherit`                          |
| `--dkt-mono`    | code font              | `ui-monospace, monospace`          |

| Variable          | Use                                               | Default                            |
| ----------------- | ------------------------------------------------- | ---------------------------------- |
| `--dkt-link`      | links                                             | `--dkt-accent`                     |
| `--dkt-accent-bg` | the ground of a chosen item                       | a mix of the accent and the ground |
| `--dkt-accent-fg` | the text on the accent                            | the ground                         |
| `--dkt-surface2`  | the ground of a button under the pointer          | `--dkt-surface`                    |
| `--dkt-soft`      | the text of a footnote                            | `inherit`                          |
| `--dkt-danger`    | a failure, such as a `crit` task of a gantt chart | red                                |

The defaults are the system colours, so the content follows the light or the dark mode of the reader with no variable.  
The content draws its own ground, and `--dkt-bg: transparent` lets the ground of the application show.  
`data-theme="dark"` or `data-theme="light"` on `.dkt` or on an element above it forces a mode.

```css
.help { --dkt-accent: #0c8794; --dkt-font: "Inter", sans-serif; }
.app[data-theme="dark"] .help { --dkt-accent: #12a8b6; }
```

## The scripts

`widgets.js` gives `window.dkt` 2 functions.

| Call                   | Does                                                                       |
| ---------------------- | -------------------------------------------------------------------------- |
| `dkt.mount(element)`   | starts the widgets, the scenes, the slides and the sounds inside `element` |
| `dkt.unmount(element)` | stops their sounds, timers and listeners, and leaves full screen           |

At load, `widgets.js` mounts every element `.dkt` of the page.  
An application that inserts a fragment later calls `dkt.mount` on it, and `dkt.unmount` before it removes it.  
Mounting an element twice does nothing the second time.  
`dkt.mount` loads the other scripts and styles that the content needs from the folder of `widgets.js`, each once for the page.

The state of a widget, such as a ticked box, is kept in the browser by the path of its page, so 2 fragments of the page keep theirs apart.

## Show a page

An application shows a page in 1 of 2 ways.

| Way                     | The application                                                                                            |
| ----------------------- | ---------------------------------------------------------------------------------------------------------- |
| rendered on the server  | reads the manifest and the fragment, writes the fragment into its own page with `dkt.css` and `widgets.js` |
| rendered in the browser | fetches the fragment, inserts it, calls `dkt.mount`, and `dkt.unmount` before the next one                 |

In both ways, the application serves the output folder at the path of `base_url`, and answers the other addresses below it with its page.  
A router in the browser catches the clicks on the links below `base_url` inside the content.  
A link to a heading of the page, such as `#ingredients`, stays a link to an anchor.

The examples below are 3 among others: dkt holds no code for a framework or a language.

### In the browser, without a framework

```html
<link rel="stylesheet" href="/help/dkt.css">
<script src="/help/widgets.js" defer></script>
<main id="docs"></main>
<script>
const docs = document.getElementById("docs");
async function show(path) {
  const html = await (await fetch(path + "fragment.html")).text();
  if (docs.firstElementChild) dkt.unmount(docs.firstElementChild);
  docs.innerHTML = html;
  dkt.mount(docs.firstElementChild);
}
docs.addEventListener("click", (event) => {
  const link = event.target.closest("a[href]");
  const url = link && new URL(link.href);
  if (!url || url.origin !== location.origin || !url.pathname.startsWith("/help/")) return;
  if (url.pathname === location.pathname && url.hash) return;
  event.preventDefault();
  history.pushState(null, "", url.pathname + url.hash);
  show(url.pathname);
});
addEventListener("popstate", () => show(location.pathname));
addEventListener("DOMContentLoaded", () => show(location.pathname));
</script>
```

### On the server, with Go

The handler serves a file of the output when one matches, and else renders a page of the application.  
The page takes its title, its menu and its headings from the manifest, and the fragment as trusted HTML.

```go
type Entry struct {
	Title    string  `json:"title"`
	URL      string  `json:"url"`
	Children []Entry `json:"children"`
}

type Manifest struct {
	Nav   []Entry `json:"nav"`
	Pages map[string]struct {
		Title    string `json:"title"`
		Fragment string `json:"fragment"`
		Toc      []struct {
			ID    string `json:"id"`
			Title string `json:"title"`
		} `json:"toc"`
	} `json:"pages"`
}

func help(dir string, page *template.Template) http.Handler {
	files := http.StripPrefix("/help", http.FileServer(http.Dir(dir)))
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		path := strings.TrimPrefix(r.URL.Path, "/help")
		if info, err := os.Stat(filepath.Join(dir, filepath.FromSlash(path))); err == nil && !info.IsDir() {
			files.ServeHTTP(w, r)
			return
		}
		var m Manifest
		raw, _ := os.ReadFile(filepath.Join(dir, "manifest.json"))
		if json.Unmarshal(raw, &m) != nil {
			http.Error(w, "no manifest", http.StatusInternalServerError)
			return
		}
		p, ok := m.Pages[path]
		if !ok {
			http.NotFound(w, r)
			return
		}
		body, _ := os.ReadFile(filepath.Join(dir, filepath.FromSlash(p.Fragment)))
		page.Execute(w, map[string]any{
			"Title": p.Title, "Nav": m.Nav, "Toc": p.Toc,
			"Content": template.HTML(body),
		})
	})
}
```

The template of the page loads `/help/dkt.css` and `/help/widgets.js`, which mounts the fragment at load.  
A build is read from the disk, so a new build shows without a new binary.

### In the browser, with Vue 3

```js
import { ref, watch, nextTick, onMounted, onBeforeUnmount } from "vue";
import { useRoute, useRouter } from "vue-router";

export default {
  template: `<div ref="box" v-html="html" @click="follow"></div>`,
  setup() {
    const route = useRoute(), router = useRouter();
    const box = ref(null), html = ref("");
    const current = () => box.value && box.value.firstElementChild;
    async function load(path) {
      const text = await (await fetch(path + "fragment.html")).text();
      if (current()) dkt.unmount(current());
      html.value = text;
      await nextTick();
      dkt.mount(current());
    }
    function follow(event) {
      const link = event.target.closest("a[href]");
      const url = link && new URL(link.href);
      if (!url || url.origin !== location.origin || !url.pathname.startsWith("/help/")) return;
      if (url.pathname === location.pathname && url.hash) return;
      event.preventDefault();
      router.push(url.pathname + url.hash);
    }
    onMounted(() => load(route.path));
    watch(() => route.path, load);
    onBeforeUnmount(() => current() && dkt.unmount(current()));
    return { box, html, follow };
  },
};
```

The page of the application loads `/help/dkt.css` and `/help/widgets.js` once.

## Look at the fragments

`dkt serve` with the theme `embed` shows each fragment inside a bare page that loads `dkt.css` and `widgets.js`, at the address of its folder.

## What the theme leaves out

| Not written                         | Why                                                                  |
| ----------------------------------- | -------------------------------------------------------------------- |
| a home page, a header, a `404.html` | the application draws them                                           |
| the files for agents                | the application serves the pages, and a host prunes the fragments    |
| the previews of links               | a link leads to a page of the application                            |
| the versions                        | `--docs-version` stops: a version is a build with its own `base_url` |
| a part of the site                  | `--only` stops: the manifest lists the whole site                    |
