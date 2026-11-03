# Colours

A site gives its own colours to a theme, for the light and the dark appearance.

`[colors.light]` and `[colors.dark]` give the colours of the 2 appearances, each one by the name of a variable of the theme.  
They apply to every page of the site, the home page included.

```
[colors.light]
accent = "#1d4ed8"
accent-bg = "#e8eefc"

[colors.dark]
accent = "#7aa2ff"
accent-bg = "#141d36"
```

| Name        | What it colours                              |
| ----------- | -------------------------------------------- |
| `bg`        | the background of the page                   |
| `surface`   | the background of blocks and tables          |
| `surface2`  | the background of inline code                |
| `line`      | borders and rules                            |
| `fg`        | the text                                     |
| `soft`      | secondary text                               |
| `muted`     | the quietest text, such as the menus         |
| `accent`    | the current item, and what the pointer is on |
| `accent-bg` | the background of the current item           |
| `link`      | links, the accent when it is not given       |

A value is a colour and nothing else.  
Any other name or value stops the build.  
The docs theme reads these variables, and the other themes have their own.

The check that runs before the build reads the contrast of the text on its ground.  
It reports a pair under 4.5 to 1, the ratio that WCAG 2.1 level AA asks for, when the site sets one of its colours.  
The pairs are `fg`, `soft`, `muted` and `link` on `bg`, `fg` and `muted` on `surface`, and `accent` on `accent-bg`.  
A colour is read when it is written `#rgb`, `#rrggbb` or `rgb(r, g, b)`, and another form is not checked.  
The colours the site leaves out are the ones of its theme.  
`colors-contrast` in `disable` turns the check off.
