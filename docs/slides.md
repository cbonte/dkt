# Slides

A page can be presented as slides, one at a time on the whole screen.

```
<!-- site: page slides -->
```

The flag `slides` cuts the page into slides.  
Without script the page reads as usual.

| Cut               | Starts a slide   |
| ----------------- | ---------------- |
| a level 2 heading | with the heading |
| a thematic break  | after the break  |

The title and what precedes the first cut make the first slide.  
A cut inside a widget does not cut.

A block quote that starts with `Notes:` holds the notes of the slide.

```
> Notes: say why the cache is cold.
```

The notes are hidden on the page.  
The key `n` shows them in the presentation.

| Key                | Does                      |
| ------------------ | ------------------------- |
| right arrow, space | shows the next slide      |
| left arrow         | shows the previous slide  |
| `Home`, `End`      | shows the first, the last |
| `n`                | shows or hides the notes  |
| `Esc`              | leaves the presentation   |

The button Present opens the first slide.  
The address `#slide-3` opens the slide 3.  
Print gives one slide per page.

## Header and footer

The `[slides]` table of the properties gives every slide a header, a footer and classes.

```
[slides]
header = "{title}"
footer = "{number} / {total}"

[slides.cover]
header = ""
class = "big"

[slides.variant.dark]
footer = ""
class = "night"
```

| Key      | Meaning                        |
| -------- | ------------------------------ |
| `header` | the text above the slide       |
| `footer` | the text under the slide       |
| `class`  | the classes added to the slide |

| Word        | Is replaced by                   |
| ----------- | -------------------------------- |
| `{title}`   | the title of the page            |
| `{number}`  | the number of the slide          |
| `{total}`   | the number of slides of the page |
| `{updated}` | the `updated` day of the page    |

The header and the footer show in the presentation and in print, not on the page.  
An empty text shows nothing.

## Cover and variants

The first slide takes the settings of `[slides.cover]` over those of `[slides]`.  
It has the class `slide-cover`, which centres its content.

A variant is a set of the same keys under a name.  
A page chooses one for its slides, and a slide chooses its own.

```
<!-- site: page slides variant=dark -->
```

```
<!-- site: slide variant=plain -->
```

The annotation `slide` applies to the slide that holds it, or that starts right after it.  
A slide takes the settings in this order, the last one winning.

1. `[slides]`
2. `[slides.cover]`, for the first slide
3. the variant of the page, or of the slide

A variant that `[slides.variant]` does not define stops the build.  
The slide has `data-variant` with the name, for the style of a site.
