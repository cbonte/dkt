# Search

Every site has a search index and a palette to use it.

Every site gets `search.json` at the root, and `search = false` in `[site]` leaves it out.  
It lists the title of each page and of each section of each page.  
Each entry has the address and the anchor that lead to it, the section above it, the description of a page, and the aliases it was given.

An `alias` annotation gives a section words that find it without being in its title.  
It applies to the section it is written in.  
A `page` annotation with the flag `no-search` leaves the page out.

```
## The check

<!-- site: alias words="no-lint skip" -->
```

The palette of the themes opens with the button of the header, with the slash key or with Ctrl+K.  
An address that ends with `?q=words` opens it on those words.  
Opened with nothing typed, it lists the pages opened from it lately, or else the pages of the site.  
The browser keeps those pages for each site, by its base address, so 2 sites of one host do not share them.  
The section a result leads to is highlighted for a moment when the page opens.

The palette matches what is typed against the titles.

| Rule                                                                                       |
| ------------------------------------------------------------------------------------------ |
| case and accents are ignored                                                               |
| each word has to be found, in any order                                                    |
| a word found at the start of a word ranks above one found inside it                        |
| a title ranks above the aliases, then the page and the section above, then the description |
| a long word with one slip of the keys still finds a title, and so do its letters in order  |
| a query that starts with `#` looks at sections only, and one that starts with `>` at pages |
| a page ranks above a section, and a shorter title above a longer one                       |
| a title is also matched without its trailing parenthesis, as `bind` in `bind (Peers)`      |
| a result under the part of the site being read ranks above the same result elsewhere       |

A theme without a palette ignores the file.  
A template of a site can read it with `fetch`.

## Previews

`previews = true` in `[site]` makes a link to another page of the site show a card with the title and the description of the page, and the section above it for a link to a heading, when the pointer rests on the link or the focus is on it.  
The cards come from the index of the search, so the site needs it, and a page that is not fetched.  
A touch screen gets no card.  
A template that is not one of the built-in themes adds `<meta name="dkt-previews" content="on">` to its `head`, and loads the script of the widgets.
