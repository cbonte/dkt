# Slides

A page can be presented as slides, one at a time on the whole screen.

```
<!-- site: page slides -->
```

The flag `slides` cuts the page into slides.  
Without script the page reads as usual.  
`widgets.js` starts the first deck of each element that `dkt.mount` starts, and loads `slides-core.js` for it.  
`dkt.unmount` leaves the presentation and stops its voice, its music and its timers, as [Embed a site in an application](../03-site/08-embed.md#the-scripts) tells.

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
The key `n` and the Notes button show them in the presentation.

| Key                                        | Does                                              |
| ------------------------------------------ | ------------------------------------------------- |
| right arrow, down arrow, `PageDown`, space | shows the next part, or the next slide            |
| left arrow, up arrow, `PageUp`             | shows the previous part, or starts the slide over |
| `Home`, `End`                              | shows the first slide, the last slide             |
| `k`, `p`                                   | plays or pauses                                   |
| `n`                                        | shows or hides the notes                          |
| `s`                                        | opens the presenter window                        |
| `Esc`                                      | leaves the presentation                           |

The button Presenter and the key `s` open a window with the notes of the slide, the title of the next slide and a timer, which follows the slide and drives it with its buttons and its arrow keys.  
The button Present opens the first slide on the whole screen.  
The address `#slide-3` opens the slide 3.  
Print gives one slide per page, also during the presentation.

The keys leave alone a key typed in a field of the slide.  
They leave alone a key held with `Ctrl`, `Alt` or the command key.  
They leave alone an arrow that a widget of the slide takes, such as a carousel.  
Space presses the button that holds the focus.  
A held `k`, `p` or `n` acts once.

## On a phone

On a touch screen, a finger moves the deck as the arrows do.

| Touch                               | Does                                              |
| ----------------------------------- | ------------------------------------------------- |
| a swipe to the left                 | shows the next part, or the next slide            |
| a swipe to the right                | shows the previous part, or starts the slide over |
| a tap on the right half of a slide  | shows the next part, or the next slide            |
| a tap on the left half of a slide   | shows the previous part, or starts the slide over |

A touch that starts on a link, a button, a field or a box that scrolls to the side stays theirs.

On a screen narrower than 640 px, or a landscape screen lower than 480 px:

- The slide takes the width, and a code block wraps its lines.
- The caption sits between the slide and the bar, in a box of 3 lines, 2 in landscape, and never covers the slide.
- The bar keeps 1 row.
- Its buttons are 44 px at least.
- It scrolls to the side behind the buttons that move the deck, which stay in view.
- It keeps clear of the home indicator of the phone.

A wider screen keeps the layout of a desktop.

## Header and footer

The `page` annotation gives every slide a header, a footer and classes.
The `slide` annotation gives them to one slide.

```
<!-- site: page slides header="{title}" footer="{number} / {total}" -->

<!-- site: slide header="" class="big" -->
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
An empty text shows nothing, so `header=""` takes away the header of the page from a slide.  
The annotation `slide` applies to the slide that holds it, or that starts right after it.  
A key of the `slide` annotation wins over the same key of the `page` annotation.

The first slide has the class `slide-cover`, which centres its content.  
An annotation before the first heading gives it a frame of its own.

## Sound

```
<!-- site: page slides sound=soft music=pad.ogg -->

<!-- site: slide narration caption="The oven heats up." -->
<!-- site: slide narration="The oven heats up, degree by degree." caption="Baking" -->
<!-- site: slide audio=intro.mp3 caption="Welcome." -->
```

| Key                | Where                 | Meaning                                                     |
| ------------------ | --------------------- | ----------------------------------------------------------- |
| `sound`            | the `page` annotation | a sound theme, which gives a cue to each change of slide    |
| `music`            | the `page` annotation | an audio file that plays softly during the presentation     |
| `narration`        | a `slide` annotation  | a flag: a voice speaks the `caption` when the slide shows   |
| `narration="text"` | a `slide` annotation  | a voice speaks the text when the slide shows                |
| `audio`            | a `slide` annotation  | an audio file that the author supplies, which plays instead |

The presentation gets a Sound button and a volume in its bar, and a button for the effects, the music and the voice once the sound is on.  
The music starts with the presentation and stops when it ends.  
A voice stops when another slide shows, and the music is lower while it speaks.  
A file of `music` or `audio` is looked for next to the page and served as a cited file with no `[[asset]]` entry, as [Sound](03-sound.md#files) tells, or it is an address.  
A slide annotation holds a voice, a frame or both.

`dkt narration record` records the voice of a `narration` into a clip beside the page, as [narration](../01-commands/10-narration.md) tells.  
A slide whose clip is not recorded yet has no voice, and the build reports it as `narration-missing`.

| The build stops on                                 | Write instead              |
| -------------------------------------------------- | -------------------------- |
| `narration` and `audio` on the same annotation     | one of them                |
| the flag `narration` with no `caption`             | a `caption` or a text      |
| a `narration` text that names an audio file or an address | `audio=intro.mp3`   |

## Frame what a voice says

A `say` annotation adds a narration to the slide, after the one of the slide, and frames the parts that it speaks of.

```
<!-- site: slide narration caption="Three points." -->
<!-- site: say narration caption="The first two." focus="first point|second point" -->
<!-- site: say audio=second.mp3 caption="Then the key word." mark="key word" -->

## Three points
```

| Key         | Meaning                                                                                    |
| ----------- | ------------------------------------------------------------------------------------------ |
| `narration` | the flag or a text, as for a slide                                                         |
| `audio`     | an audio file, as for a slide                                                              |
| `caption`   | the text shown under the slide while the narration plays, here and on a `slide` annotation |
| `focus`     | words of the slide, separated by `\                                                        |
| `mark`      | words of the slide, separated by `\                                                        |

The narrations play one after the other: the one of the slide, then each `say` in the order of the page.  
A pause of a moment separates 2 narrations.  
While a `say` plays, the parts that hold its words are framed and the other framed parts fade.  
A marked word is lit where it stands, and a mark that sits in code or in one line of a paragraph needs no frame.  
When the last one ends, the slide shows as usual.  
A part is a paragraph, a heading, a code block, a list item or a table row.  
A mark is the words of 1 text, with no formatting inside them.  
A `say` goes before the content of its slide, with the annotation of the slide.  
Without `focus` and `mark`, a `say` only adds a voice.  
A `say` whose clip is not recorded yet frames nothing and has no voice.  
Words that no part of the slide holds stop the build.

Without sound, the arrow keys step through the same parts, and the right arrow after the last one shows the next slide.  
Another slide, the end of the presentation and the sound turned off stop the chain.

## Steps and arrivals

A slide always starts at its beginning: after the right arrow on its last part, the left arrow, a click on its cell, Auto, the button that starts it over, `Home` and `End`.  
At its beginning, nothing is framed.  
With the sound and the voice on, its narrations play from the first one.

The right arrow shows the next part, else the next slide, and does nothing after the last part of the last slide.

| Where                                                           | The left arrow shows              |
| --------------------------------------------------------------- | --------------------------------- |
| on a part after the first                                       | the previous part                 |
| on the first part, less than 2.5 seconds after it began to play | the previous slide                |
| on the first part, later or in silence                          | the same slide from its beginning |
| at the beginning of the slide                                   | the previous slide                |

A part that the arrows reach plays its narration while the voice runs.  
In pause or without sound, the arrows only show the part and its caption.  
The left arrow on the first part that a `say` frames goes back past the narration of the slide.

## Play and pause

| Press of Play                       | Does                                             |
| ----------------------------------- | ------------------------------------------------ |
| while a voice or a wait runs        | pauses the voice, the silence and the next slide |
| in pause                            | goes on from where it stopped                    |
| when nothing runs                   | tells the slide again from its beginning         |
| without sound or with the voice off | turns them on and tells the slide                |

The button reads Pause while a narration plays, during the silence between 2 narrations and while the next slide waits.  
A slide reached in pause stays silent and paused, and Play tells it from its beginning.  
A voice reached in pause is never the voice that was held before.  
A tab that hides pauses the presentation.  
A slide without narration rests, and Auto waits there for the arrow or a click.  
A deck without narration has no Play and no Auto button.

A narration that fails to load leaves its caption the time to read it, then the next one plays.  
After 2 failures in a row, the voice stops and the bar says Voice unavailable.  
Play tries the voice again.

## Reveal

The flag `reveal` of the `page` annotation hides the list items and the blocks that a narration frames until it reaches them.  
The parts of the first narration that frames show from the beginning, so that a slide never opens empty.

```
<!-- site: page slides reveal -->
```

A table row, a mark and the text that no narration names stay visible.  
On the page, outside the presentation, everything shows.

## Captions, speed and progress

The presentation bar has a Captions button, which shows the `caption` of the narration under the slide.  
Without sound, the caption of the part that the arrows reach shows too.  
A deck without caption has no Captions button.  
The Auto button shows the next slide a moment after the last narration of a slide ends, while the sound is on.  
Auto is on at first, and the browser keeps the choice.  
Auto turned off during that moment keeps the slide.  
The Speed button of the sound goes through 1, 1.25 and 1.5 times the speed of the recording, with the pitch of the voice kept.  
A bar above the controls has a cell for each slide, as wide as its narrations are many.  
A cell is full for a slide that was passed, and fills with the voice of the current slide.  
A click on a cell shows the slide from its beginning, and the cells change at once.
