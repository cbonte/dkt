# Sound

The scenes, the slides and the scripts of a site share 1 sound engine.  
It makes its sounds in the browser, so a cue weighs nothing.

The sound is off until the reader presses the Sound button, a speaker mark with no text, which is also the gesture that lets the browser play.  
The browser keeps the choice and the volume for the next visit.  
A sound that was on starts again at the first click or key of that visit.

## Channels

The sound has 3 channels that the reader turns off one by one.

| Channel | Holds                                                                              |
| ------- | ---------------------------------------------------------------------------------- |
| `fx`    | the cues, the notes, the noises, the voices of the story and the files played once |
| `music` | the loops                                                                          |
| `voice` | the narration                                                                      |

The buttons Effects, Music and Voice show once the sound is on, for the channels that the page plays, and only when it plays 2 or more.  
The browser keeps the buttons that the reader turned off.  
With the voice off, no narration plays and a step does not wait for it.  
With the music off, the loops go on in silence, so that the music comes back in time.

A page that plays a narration also has a Speed button, which goes through 1, 1.25 and 1.5 times the speed of the recording.  
The pitch of the voice stays the same, and the browser keeps the choice.

## Cues

A cue is a short sound of the library.

| Cue       | Sounds like                  |
| --------- | ---------------------------- |
| `click`   | a light click                |
| `tick`    | a short high tick            |
| `pop`     | a bubble that rises          |
| `ding`    | a bell                       |
| `whoosh`  | a sweep of air               |
| `success` | 4 notes that climb           |
| `error`   | 2 low beeps                  |
| `riser`   | a swell that builds up       |
| `drop`    | a fall that ends with a thud |
| `typing`  | 3 clicks in a row            |

## Themes

A theme gives a cue to the events of a page, so that nothing is written for them.

| Theme    | Sounds                                                   |
| -------- | -------------------------------------------------------- |
| `none`   | none, the default                                        |
| `soft`   | light cues, a little quiet                               |
| `arcade` | brighter cues, 5 semitones higher, with bells and sweeps |

| Event     | Happens when                                 |
| --------- | -------------------------------------------- |
| `step`    | a scene moves to a step                      |
| `slide`   | a presentation shows another slide           |
| `flash`   | a word fades out of a point                  |
| `wave`    | an element of a wave lights, each one higher |
| `compute` | dots grow while they compute                 |
| `arrive`  | a dot ends a move                            |
| `light`   | a part of the figure plays a move            |

A cue is placed between the speakers where its element lies in the figure.
A cue of a move is shortened and softened to the length of that move.  
A short move that repeats in a loop gives its event a cue at most once in a while, so that a story that runs through many layers does not pile up sounds.

## Scenes

A scene chooses a theme with `soundtheme` in its block or in 1 scene, and calls the functions of the sound in its story.  
See [Animated scenes](02-scenes.md) for the functions, the `[sounds]` table and the narration.

## Slides

A page with slides chooses a theme, a music and the voice of each slide in its annotations.

```
<!-- site: page slides sound=soft music=pad.ogg -->

<!-- site: slide narration caption="Welcome to the tour." -->
<!-- site: slide audio=intro.mp3 -->
```

The presentation gets a Sound button and a volume in its bar, the volume showing while the sound is on.  
It plays the cue of the event `slide` at each change, the voice of the slide that shows and the music in a loop.  
See [Slides](04-slides.md).

## Any page

The script of a page may use the engine with the files `sound.js` and `sound.css` that the site writes next to `widgets.js`.

```js
var sound = DktSound.create({seeking: false}, {});
sound.theme("soft");
DktSound.bind(sound, {button: button, slider: slider, root: document});
sound.event("step");
sound.cue("success");
```

| Call                              | Does                                                           |
| --------------------------------- | -------------------------------------------------------------- |
| `create(clock, files)`            | makes the sound of the page, from a clock and a map of files   |
| `bind(sound, ui)`                 | joins a button and a volume slider to it, and keeps the choice |
| `sound.theme(name)`               | chooses the theme                                              |
| `sound.event(kind, options)`      | plays the cue that the theme gives to the event                |
| `sound.cue(name, semitones, pan)` | plays a cue                                                    |
| `sound.narrate(name, onDone)`     | plays a file as a voice, which lowers the loops                |
| `sound.preload(name)`             | loads the file of a voice before its turn                      |
| `sound.rate(speed)`               | sets the speed of the voices, from 0.5 to 2                    |
| `sound.loop(name, volume)`        | plays a file again and again                                   |
| `sound.fade(name, volume, ms)`    | brings a loop to a volume                                      |

The clock has a `seeking` flag.  
While it is true, nothing plays.

`narrate` gives the handle of the voice, or null when no voice plays.

| Handle     | Is                                      |
| ---------- | --------------------------------------- |
| `el`       | the audio element                       |
| `pause()`  | holds the voice                         |
| `resume()` | lets the held voice go on               |
| `stop()`   | ends the voice                          |
| `position` | how far the voice has gone, from 0 to 1 |

`onDone(ok)` is called once, with true when the voice ends and with false when it fails to load or to start.  
A pause and a stop never call it.  
A voice that `preload` loaded plays from the same element, so the file is fetched once.  
A voice of another origin plays from its element alone, at the volume of the page.

## Files

An audio file is never written into the page.  
The page names it, and the browser fetches it when it plays, a moment before its turn.  
The build refuses a name that is not audio and a file that is not there.

| Written as             | Is                                                             |
| ---------------------- | -------------------------------------------------------------- |
| `"voice.mp3"`          | a file next to the page, which the site serves as a cited file |
| `"https://host/a.mp3"` | an address, played as it is                                    |
| `"/media/a.mp3"`       | an address of the site, played as it is                        |

The page keeps writing the path of the file, and the site turns it into the address.  
A file of the folder of the site needs no `[[asset]]` entry.  
The site serves it alone, as [Cited files](../03-site/01-properties.md#cited-files) tells.  
A file that an `[[asset]]` directory holds is served at the address of the directory.  
A file outside the folder of the site needs an `[[asset]]` entry, and the build stops without one.

```toml
[[asset]]
src = "shared/sounds"
url = "/sounds"
```

A page that no site builds keeps the path as written, and the file stays next to it.

The address of a file that the site serves ends in `?v=` and the first 10 hexadecimal digits of the SHA-256 of the file.  
A new recording gets a new address, so that no browser plays the old one from its cache.  
An address written by the author stays as it is.

A clip that `dkt narration record` records needs no `[[asset]]` entry.  
The site copies it into a folder `narration` beside the page that plays it.  
See [narration](../01-commands/10-narration.md).
