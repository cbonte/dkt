# Animated scenes

A `scenes` block plays stories over an SVG figure.  
A story is a list of lines in a small language, with 1 statement on each line.  
The site reads the story when it builds, so a mistake stops the build at its line.

The `scene` widget lights the parts of a figure step by step from a list.  
A `scenes` block moves dots, writes labels and counts over a figure, and the reader can pause it, step through it and leave it.

## The block

A fenced block whose language is `scenes` holds TOML.

````markdown
```scenes
figure = "machine.svg"
program = "machine.scenes"
title = "The machine"

[[scene]]
key = "run"
name = "Run"
title = "A request runs"
steps = ["The request arrives.", "The core computes."]
now = ["Receiving", "Computing"]
done = "Answered"
```
````

| Key                                   | Meaning                                                                                                  |
| ------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| `figure`                              | the SVG file, relative to the page                                                                       |
| `program`                             | the file of the story, relative to the page                                                              |
| `script`                              | the story written in the block, in place of `program`                                                    |
| `style`                               | a stylesheet or a list of them, written in the page with the block                                       |
| `title`, `eyebrow`, `caption`, `hint` | the words around the figure                                                                              |
| `legend`, `legendLabel`, `planLabel`  | the key of the colours under the figure                                                                  |
| `[labels]`                            | the words of the controls, with English defaults                                                         |
| `[sounds]`                            | the audio files of the story, as `name = "file.ogg"`, relative to the page                               |
| `[inlay]`                             | the zones where the boxes sit, and `pad`, the width of the free columns kept on each side of the drawing |
| `[[sources]]`, `[[targets]]`          | the sets that the reader can choose and what they link to                                                |
| `[[scene]]`                           | 1 scene, see below                                                                                       |

A block needs a `figure`, a `program` or a `script`, and at least 1 `[[scene]]`.  
The story and the block must name the same scenes.

### A scene

| Key                        | Meaning                                                                      |
| -------------------------- | ---------------------------------------------------------------------------- |
| `key`                      | the name of the scene in the story                                           |
| `name`, `title`, `eyebrow` | the button, the title and the line above it                                  |
| `about`                    | 1 or 2 sentences that say what the scene shows, written above the figure     |
| `steps`                    | the text of each step, written in the page for readers without script        |
| `now`                      | the text of the Now box for each step, as many as `steps`                    |
| `done`                     | the Now text when the scene ends                                             |
| `rows`                     | the rows of the Now box, as texts or as `{ label = "Prompt", text = "..." }` |
| `notes`, `repeat`          | the lines shown when the scene ends                                          |
| `lit`                      | the keys of the sources that stay lit while it plays                         |
| `plan`, `legend`           | the classes given to the stack and their key                                 |
| `sound`                    | when true, the scene turns the sound on the first time it starts             |
| `keep`                     | when true, the drawing stays as the story left it                            |

A text in `steps` and `notes` may hold `code` spans between backticks.

### Sources, targets and labels

A source is a set of the figure that the reader can choose, and a target is an end that sources link to.  
Choosing a source lights it and draws a curve from its origin to each target it links to.

| Key           | Meaning                                                                                                                                                                       |
| ------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `[[sources]]` | `key`, `name`, `text`, `origin` (a point), `to` (the keys of targets), `color`, and `button = false` to leave it out of the key                                               |
| `[[targets]]` | `key`, `name`, `text`, `at` (a point), `color`                                                                                                                                |
| `[labels]`    | `source`, `target`, `to`, `from`, `sound`, `volume`, `effects`, `music`, `voice`, `play`, `pause`, `resume`, `again`, `now`, `fullscreen` and the other words of the controls |

## The figure

The figure marks what the engine acts on with attributes.

| Attribute                                | Marks                                                                                                  |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| `data-anim`                              | the layer where the story draws. `data-reach` on it gives how near a tracked dot must be, in its units |
| `data-part="name"`                       | a part that the story can animate with `light`                                                         |
| `data-stack`                             | an element of an ordered stack, from the bottom up                                                     |
| `data-track="label"`                     | an element that a dot lights when it passes near                                                       |
| `data-kind="x"`                          | a free value, read as `.kind` on a stack element                                                       |
| `data-source="key"`, `data-target="key"` | the ends of a relation                                                                                 |
| `data-links`                             | where the links are drawn, else next to the layer                                                      |
| `data-name="x"`                          | an element that the story finds with `named("x")`, such as a route, an orbit, a slot or a node         |
| `data-sprite="x"`                        | a drawing, kept in `defs`, that the story copies with `sprite("x", point)`                             |

The ids of the figure take a prefix, so that 2 figures of a page never clash.  
A selector of the story names an id without it.

## The language

A file holds scenes and shared statements.  
The shared statements run before each scene.  
`#` starts a comment.

```
to mid(b)
  return (attr(b, "x") + 5, attr(b, "y") + 5)
end

scene run
  step 0
  let p = dot(500, 400)
  move p via (500, 100) speed 300
  compute p for 700ms say "Computing"
  step 1
  wait 1s
end
```

Values are numbers, texts, `true`, `false`, `none`, lists `[1, 2]`, points `(x, y)` and objects `{class: "box"}`.  
A duration is `400ms` or `1.3s` and is a number of milliseconds.  
An empty list, an empty object, an empty text, 0 and `none` are false.  
`==` compares lists and objects by content.  
`a < b < c` means `a < b and b < c`.  
A property that does not exist and an index out of range are errors.

| Statement         | Form                                                                                                     |
| ----------------- | -------------------------------------------------------------------------------------------------------- |
| declare, change   | `let x = e`, `x = e`, `x += e`, `x.name = e`, `x[i] = e`                                                 |
| choose            | `if c`, then `elif c` and `else` as needed, closed by `end`                                              |
| repeat            | `for x in e` or `for [a, b] in e` or `while c`, closed by `end`                                          |
| procedure         | `to f(a, b)`, closed by `end`, and `return e`                                                            |
| in parallel       | `together`, with `also` between the branches, closed by `end`, or `together for x in e`, closed by `end` |
| in the background | `start name`, closed by `end`, then `finish name`, or `later 400ms`, closed by `end`                     |
| call              | `f(a, b)`                                                                                                |

A statement runs once the one before it has finished.  
Starting a name again replaces the earlier block under that name.  
A story stops at once when the reader leaves the scene.

### Commands

| Command                                     | Does                                                                                                       |
| ------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| `step 2`                                    | moves the text to its step 2                                                                               |
| `wait 1s`                                   | waits                                                                                                      |
| `say "text"`, `say "text" busy`             | writes the Now line                                                                                        |
| `glide p to (x, y), q to (x, y) over 500`   | moves dots together, with `each f` to call `f` at each frame                                               |
| `move p via (x, y), (x, y) speed 300`       | moves a dot through points                                                                                 |
| `move p along route speed 240`              | moves a dot or a sprite along a route, which is an element of the drawing or an SVG path written as a text |
| `compute p, q for 700ms say "text"`         | makes dots swell while they compute                                                                        |
| `wave list 30ms`                            | lights the elements of a list one after the other                                                          |
| `swell p, q on`                             | makes dots big, or `off`                                                                                   |
| `light "part" "name" on`                    | starts or stops a move of a part                                                                           |
| `add "hot" to a, b`, `drop "hot" from a, b` | adds or removes a class                                                                                    |
| `remove p, q`                               | removes elements                                                                                           |
| `emit at (x, y) "text"`                     | writes a word that fades                                                                                   |
| `row 0 "text"`                              | writes a row of the Now box                                                                                |

`move p along route speed 240 laps 4.15` turns 4.15 times along a route that closes, such as a circle.  
`backwards(route)` walks a route from its end.  
`move` accepts `tracked` and `tracked by report`.  
A tracked dot lights the `data-track` element it passes, swells, and calls the procedure `report(label, x)` of the story when the nearest element changes, with `none` when the dot leaves.

### Names

A story may use the names it defines, the built-in functions and the names of the figure.  
A name that nothing defines stops the build.

| Kind               | Names                                                                                                       |
| ------------------ | ----------------------------------------------------------------------------------------------------------- |
| built-in functions | `range len floor ceil round abs min max enumerate num trim sortBy hypot sin cos sqrt random str join fixed` |
| layers             | `layers base top z`                                                                                         |
| steps and text     | `step wait say stepText restText focus sentence`                                                            |
| time and keys      | `clock key`                                                                                                 |
| sound              | `tone noise hum hiss sound`                                                                                 |
| elements           | `label labelAt dot dotAt sprite shape`                                                                      |
| commands           | `glide glideAll follow travel travelPath compute wave swell light emit row rowNote plan remove`             |
| the drawing        | `addClass dropClass contains attr setAttr data retext style pos centre select query textWidth box`          |
| routes             | `named startOf lengthOf backwards`                                                                          |

## The controls

The reader can play and pause a scene, step with Next and Previous, jump to a step from its number, pick a scene, choose a source or a target in the figure, and open the figure in full screen.  
Arrow keys, space and Escape work in full screen.  
The address `#key` opens a scene of the first figure of a page, and `?scenes=a,b` offers only those scenes.  
`clock()` gives the time of the scene in milliseconds, and it stands still while the scene is paused.  
A loop that draws a frame, then waits `16ms`, reads `clock()` to move at the same speed on every screen.  
When the reader jumps to a step, the clock leaps forward, so a loop bounded by `clock()` ends at once.  
`key("left")` tells whether a key is held, and so do `"right"`, `"up"`, `"down"` and `"space"`.  
The keys are read while the picture has the focus, which a click on it gives.  
Once a story has read a key, the arrow keys and space steer the story and no longer step the scene.  
Under reduced motion no wait is shorter than half a second.

## Sound

A story that makes a sound, a block with a `[sounds]` table and a block with a `soundtheme` show a Sound button and a volume in the header.  
The sound is off until the reader presses the button, and the page [Sound](sound.md) tells the rest: the cues, the themes and the controls.

| Where              | Key            | Meaning                                                                      |
| ------------------ | -------------- | ---------------------------------------------------------------------------- |
| the block, a scene | `soundtheme`   | the theme that gives a cue to the events of the scenes, or `"none"`          |
| the block          | `[sounds]`     | the audio files of the story, as `name = "file.ogg"`                         |
| a scene            | `narration`    | the name of the sound to play at each step, as many as `steps`               |
| a scene            | `sound = true` | turns the sound on the first time the scene starts, until the reader chooses |

| Function                      | Plays                                                                              |
| ----------------------------- | ---------------------------------------------------------------------------------- |
| `cue("pop", 3, -0.5)`         | a cue of the library, shifted by 3 semitones, at the left of the speakers          |
| `tone(hertz, ms)`             | a note, with `"sine"`, `"square"`, `"sawtooth"` or `"triangle"` as a 3rd argument  |
| `noise(ms)`                   | a burst of noise, such as a shock                                                  |
| `hum("name", hertz, volume)`  | a voice that sounds on, such as an engine, until its volume is 0 or the scene ends |
| `hiss("name", volume, hertz)` | a voice of noise around a pitch, such as the wind or the gravel                    |
| `sound("name")`               | an audio file of the `[sounds]` table, once                                        |
| `loop("name", volume)`        | an audio file of the `[sounds]` table again and again, fading in                   |
| `fade("name", volume, ms)`    | brings a loop to a volume, and ends it at 0                                        |

`tone` and `noise` take a volume from 0 to 1, then a pan from -1 to 1.  
`sound` takes a volume, then a pan.  
Call `hum` at each frame with the new pitch and volume to follow a speed.  
A step waits for the narration of the step before it to end, then for a moment of silence, so the voice sets the pace.  
A story that loops over its steps narrates each step the first time it is reached, and the loops that follow keep their own pace.  
Play again starts a new run, which narrates again.  
Without sound the scene keeps its own pace.  
A paused scene is silent, and so is a jump to a step: the sounds of the steps it passes do not play.  
Leaving the scene stops every sound.  
The build stops on a cue, a theme or a sound that does not exist.

````markdown
soundtheme = "soft"

[sounds]
crash = "crash.wav"
voice1 = "step-1.mp3"

[[scene]]
key = "run"
narration = ["voice1"]
````
