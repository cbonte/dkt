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
| `[camera]`                            | the camera that frames a part of the drawing in a narrow column, see [The camera](#the-camera)           |
| `[[sources]]`, `[[targets]]`          | the sets that the reader can choose and what they link to                                                |
| `[[scene]]`                           | 1 scene, see below                                                                                       |
| `autonext`                            | the seconds before the next scene starts by itself, 10 by default, 0 for never                           |
| `continue`                            | the page after this block, as `{ text = "Next", href = "next.md" }`, offered once the last scene is over |

A block needs a `figure`, a `program` or a `script`, and at least 1 `[[scene]]`.  
The story and the block must name the same scenes.

### A scene

| Key                        | Meaning                                                                           |
| -------------------------- | --------------------------------------------------------------------------------- |
| `key`                      | the name of the scene in the story                                                |
| `name`, `title`, `eyebrow` | the button, the title and the line above it                                       |
| `about`                    | 1 or 2 sentences that say what the scene shows, written above the figure          |
| `steps`                    | the text of each step, written in the page for readers without script             |
| `now`                      | the text of the Now box for each step, as many as `steps`                         |
| `done`                     | the Now text when the scene ends                                                  |
| `rows`                     | the rows of the Now box, as texts or as `{ label = "Prompt", text = "..." }`      |
| `notes`, `repeat`          | the lines shown when the scene ends                                               |
| `lit`                      | the keys of the sources that stay lit while it plays                              |
| `plan`, `legend`           | the classes given to the stack and their key                                      |
| `sound`                    | when true, the scene turns the sound on the first time it starts                  |
| `keep`                     | when true, the drawing stays as the story left it                                 |
| `deeper`                   | the links to scenes elsewhere, as `{ text = "Ovens", href = "ovens.md#preheat" }` |

A text in `steps` and `notes` may hold `code` spans between backticks.

The `href` of a `deeper` link is a page of the site, written as a path from the page with an optional `#key` that opens a scene, or an address.  
A page that the site serves is written with the address it has there.

### A figure written as a template

A `figure` whose name ends in `.j2` is a template of the block: dkt writes the drawing from it with the `vars` table of the block.  
It repeats a part, reads a number or shares drawings between figures, with `for`, `{{ name }}`, `include` and `import`.

```toml
figure = "row.svg.j2"
vars = { n = 8 }
```

An `include` and an `import` name a file by its path from the folder of the page.  
A name that the template reads and `vars` does not give stops the build.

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
A `url(#id)` in the style of the figure or of the block names an id without it too.

The player sets 6 colours on the figure, which its style reads.

| Variable        | Colour                     |
| --------------- | -------------------------- |
| `--dkt-ground`  | the ground of the figure   |
| `--dkt-surface` | the inside of a box        |
| `--dkt-ink`     | the text and the outlines  |
| `--dkt-muted`   | the secondary text         |
| `--dkt-rule`    | the rules and the links    |
| `--dkt-accent`  | what moves and what is lit |

They come from the colours of the content, so a figure follows the theme of a site and the variables of an application.

## The language

A file holds scenes and shared statements.  
The shared statements run before each scene.  
`#` starts a comment.

```
function mid(b)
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

| Statement         | Form                                                                                                                    |
| ----------------- | ----------------------------------------------------------------------------------------------------------------------- |
| declare, change   | `let x = e`, `x = e`, `x += e`, `x.name = e`, `x[i] = e`                                                                |
| choose            | `if c`, then `else if c` and `else` as needed, closed by 1 `end`                                                        |
| repeat            | `for x in e` or `for [a, b] in e` or `while c`, closed by `end`                                                         |
| function          | `function f(a, b)`, closed by `end`, and `return e`                                                                     |
| in parallel       | `parallel`, with `and` alone on a line between the branches, closed by `end`, or `parallel for x in e`, closed by `end` |
| in the background | `async name`, closed by `end`, then `await name`, or `after 400ms`, closed by `end`                                     |
| call              | `f(a, b)`                                                                                                               |

A statement runs once the one before it has finished.  
`async` with a name already running replaces the earlier block under that name.  
`and` inside an expression stays the boolean operator.  
A story stops at once when the reader leaves the scene.

### Comments and logs

`#` starts a comment, which runs to the end of the line.  
The language has no other form of comment.

`log(a, b)` writes its arguments to the console of the browser, on 1 line, after the key of the scene and the line of the story.  
In the scene `run`, `log("x =", x)` at line 12 writes `[run:12] x = 4`.  
A list, a point and an object are written as values, such as `[1, 2]` and `{a: "b"}`.  
The reader never sees a log on the page.

An error that stops a story is written to the console in the same form, such as `[run:7] unknown name p`.  
An error in a block of `async` or `after` stops that block and is written in the same form.

### Words of the language

These words belong to the language:

`let if then else end for in while to return function parallel async await after scene and or not true false none via along speed laps tracked by each say busy on off at step wait move compute wave grow light addClass removeClass delete flash row camera all`

- A word of the language names no variable, parameter, function or loop variable.
- `let after = 1` stops the build with `expected a name, found after`.
- `function delete(x)` stops the build with `expected a name, found delete`.
- A word of the language is no value, except `true`, `false` and `none`.
- `let s = step` stops the build with `` `step` is a word of the language ``.
- A key of an object and a property may be a word of the language, as in `{to: 1}` and `o.to`.

### Functions

A function of the story is a value.  
A variable, a list, an object and an argument can hold it, and a call runs it.  
A function sees the names of the block where it is written, even once that block has returned.

```
function adder(n)
  function plus(x)
    return x + n
  end
  return plus
end

scene run
  let add3 = adder(3)
  say str(add3(4))
end
```

| Case                                                      | What happens                                                                                       |
| --------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| `let f = function g(x)`                                   | the build stops with `` `function` is a word of the language ``                                    |
| a call before the line `function f` has run               | the story stops with `unknown name f`                                                              |
| a shared function that reads a variable of the scene      | the story stops with `unknown name v`, since `v` is not in the block where the function is written |
| `tracked by f`, with `f` a parameter or a nested function | the story stops with `unknown name f` when the dot first passes an element                         |

`tracked by` takes the name of a function written among the shared statements or at the top of the scene.  
Any other function, held in a variable or a parameter, goes to `move` with `each`, or to a function of the figure.

### Commands

| Command                                         | Does                                                                                                       |
| ----------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| `step 2`                                        | moves the text to its step 2                                                                               |
| `wait 1s`                                       | waits                                                                                                      |
| `say "text"`, `say "text" busy`                 | writes the Now line                                                                                        |
| `move p to (x, y), q to (x, y) in 500ms`        | moves dots together, with `each f` to call `f` at each frame                                               |
| `move p via (x, y), (x, y) speed 300`           | moves a dot through points                                                                                 |
| `move p along route speed 240`                  | moves a dot or a sprite along a route, which is an element of the drawing or an SVG path written as a text |
| `compute p, q for 700ms say "text"`             | makes dots grow while they compute                                                                         |
| `wave list 30ms`                                | lights the elements of a list one after the other                                                          |
| `grow p, q on`                                  | makes dots big, or `off`                                                                                   |
| `light "part" "name" on`                        | starts or stops a move of a part                                                                           |
| `addClass a, b "hot"`, `removeClass a, b "hot"` | adds or removes a class, which comes last                                                                  |
| `delete p, q`                                   | removes elements                                                                                           |
| `flash "text" at (x, y)`                        | writes a word that fades                                                                                   |
| `row 0 "text"`                                  | writes a row of the Now box                                                                                |
| `camera "gate" in 600ms`                        | frames a part of the drawing in a narrow column, see [The camera](#the-camera)                             |

`wave` takes what `addClass` and `removeClass` take: layers, the elements that `select()` and `query()` give, and lists of them.  
`move p along route speed 240 laps 4.15` turns 4.15 times along a route that closes, such as a circle.  
`backwards(route)` walks a route from its end.  
`move` accepts `tracked` and `tracked by report`.  
A tracked dot lights the `data-track` element it passes, grows, and calls the function `report(label, x)` of the story when the nearest element changes, with `none` when the dot leaves.

### Names

A story may use the names it defines, the built-in functions and the names of the figure.  
A name that nothing defines stops the build.

| Kind               | Names                                                                                                           |
| ------------------ | --------------------------------------------------------------------------------------------------------------- |
| built-in functions | `range len floor ceil round abs min max enumerate num trim sortBy hypot sin cos sqrt random str join fixed log` |
| layers             | `layers base top z`                                                                                             |
| steps and text     | `step wait say stepText restText focus sentence`                                                                |
| time and keys      | `clock key`                                                                                                     |
| sound              | `tone noise hum hiss sound`                                                                                     |
| elements           | `label labelAt dot dotAt sprite shape`                                                                          |
| commands           | `move moveAll follow travel travelPath compute wave grow light flash row rowNote plan delete camera`            |
| the drawing        | `addClass removeClass contains attr setAttr data retext style pos centre select query textWidth box`            |
| routes             | `named startOf lengthOf backwards`                                                                              |

## What the lint checks

`dkt lint` reads each `scenes` block of a page.  
It reports the mistakes that stop the build, with the build's own message, and what the build lets through:

| Report                                        | Meaning                                                       |
| --------------------------------------------- | ------------------------------------------------------------- |
| the story or the block does not read          | the same message as the build, found before it                |
| a figure above 100 KiB                        | a page with several figures becomes slow to load              |
| a scene with no voice beside one that has one | the voice would stop between 2 scenes                         |
| a spoken text with a sign that a voice reads  | `narration-signs`, as [lint](../01-commands/06-lint.md) tells |
| a `deeper` link to a file that does not exist | the link would lead nowhere                                   |

## The controls

The controls sit in one player under the list of scenes.  
Its transport buttons restart the scene, go to the previous step, play or pause, and go to the next step, and the numbers beside them go to a step.  
Previous and Next count from the number shown, so a step that the story repeats keeps its place in the sequence.  
Its tools, at the end, are the sound and the full screen, which are marks with no text.  
In a narrow column the list of scenes scrolls sideways and the player wraps on 2 or 3 lines.  
A click on the figure pauses the scene or resumes it.  
A scene that has played to its end, once its last voice is over, shows a card over the figure.  
The card offers the next scene, which starts by itself after 10 seconds unless the reader acts, and a button to stay on the scene.  
The card of the last scene says Finished, and offers to play again or to go back to the first scene.  
The links of the `deeper` key of the scene show on the card and under the figure.  
A step chosen while the scene plays goes on playing from that step.  
The reader can also jump to a step from its number, pick a scene, choose a source or a target in the figure, and open the figure in full screen.  
Arrow keys, space and Escape work in full screen.  
The address `#key` opens a scene of the first figure of a page, and `?scenes=a,b` offers only those scenes.  
`clock()` gives the time of the scene in milliseconds, and it stands still while the scene is paused.  
A loop that draws a frame, then waits `16ms`, reads `clock()` to move at the same speed on every screen.  
When the reader jumps to a step, the clock leaps forward, so a loop bounded by `clock()` ends at once.  
Each run starts from the drawing as the figure draws it.  
The classes, attributes, texts and inline styles that a story changed come back when a run starts, when the reader jumps to a step and when the scene changes.  
When the reader jumps to a step, the steps before it write no `flash` word.  
When the reader jumps to a step, the CSS animations that the steps before it started stand at their end.  
The step reached starts its own animations, and a pause holds them where they stand.  
A CSS animation that repeats forever plays on.  
Under reduced motion the figure plays no CSS animation, so an animation that brings an element in starts `from` its hidden state and ends on its style at rest.  
`key("left")` tells whether a key is held, and so do `"right"`, `"up"`, `"down"` and `"space"`.  
The keys are read while the picture has the focus, which a click on it gives.  
Once a story has read a key, the arrow keys and space steer the story and no longer step the scene.  
Under reduced motion no wait is shorter than half a second.

`widgets.js` loads the player, `scenes.js`, with `scenes-run.js`, `scenes-kit.js`, `sound.js` and `scenes.css`, for a page that holds a block.  
The player starts the figures of each element that `dkt.mount` starts.  
`dkt.unmount` stops the scene, its sound and its timers, and leaves full screen, as [Embed a site in an application](../03-site/08-embed.md#the-scripts) tells.

## The camera

A figure drawn for a wide screen shows its text too small to read in a narrow column.  
The camera frames a part of the drawing at each step, and that part fills the figure.  
It acts only in a column narrower than `below`.  
A wider column shows the whole figure, as a block with no `[camera]` does.

````markdown
[camera]
below = 640
margin = 16
duration = 600
ratio = 1.4
````

| Key        | Meaning                                                                            |
| ---------- | ---------------------------------------------------------------------------------- |
| `below`    | the width of the column in pixels under which the camera frames, which is required |
| `margin`   | the space added around the box of an element, in units of the figure, 0 by default |
| `duration` | the time in milliseconds of a move whose `camera` gives no time, 0 by default      |
| `ratio`    | the width divided by the height of a frame, the ratio of the figure by default     |

`camera` names what the camera frames, and `in` gives the time of the move.

```
scene run
  step 0
  camera "gate" in 600ms
  step 1
  camera (600, 280, 300, 200), named("oven")
  step 2
  camera all
end
```

| Target                                      | Frames                                                           |
| ------------------------------------------- | ---------------------------------------------------------------- |
| `all`                                       | the whole figure                                                 |
| `(x, y, w, h)`                              | the rectangle, in units of the viewBox of the figure, as written |
| `"gate"`                                    | the elements marked `data-part="gate"` or `data-name="gate"`     |
| `named("x")`, `select("#a")`, `query(".b")` | these elements, and a layer frames its element                   |
| `a, b`                                      | the smallest rectangle that holds all the targets                |

The box of an element grows by `margin` on each side.  
The frame holds the target, is centred on it and has the shape of the figure, so the figure keeps its size on the page.  
With a `ratio`, the frame has that shape and the figure takes the height of the frame: a `ratio` below that of the figure makes a wide, flat figure taller in a narrow column.  
A frame as high as the figure shows the whole figure.  
A frame that would reach past an edge of the figure slides back inside it.  
A target as large as the figure shows the whole figure.  
`camera` starts the move and the story goes on at once, so a story keeps the same pace at every width.  
A pause holds the move, a jump to a step lands it at once, and under reduced motion every move lands at once.  
A scene that ends brings the camera back to the whole figure, unless the scene has `keep`.  
Leaving a scene and starting it again show the whole figure at once.  
The boxes over the figure stay where they are, and the camera neither moves nor cuts them.  
When the column crosses `below`, in full screen or when the window changes size, the camera frames or lets go at once.

The build stops on a `camera` statement in a block with no `[camera]`.  
It stops as well on a text that no `data-part` or `data-name` of the figure holds, and on a rectangle written with a width or a height of 0 or less.

## Sound

A story that makes a sound, a block with a `[sounds]` table and a block with a `soundtheme` show a Sound button, a volume and the channel buttons in the player.  
The sound is off until the reader presses the button, and the page [Sound](03-sound.md) tells the rest: the cues, the themes and the controls.

| Where              | Key            | Meaning                                                                      |
| ------------------ | -------------- | ---------------------------------------------------------------------------- |
| the block, a scene | `soundtheme`   | the theme that gives a cue to the events of the scenes, or `"none"`          |
| the block          | `[sounds]`     | the audio files of the story, as `name = "file.ogg"`                         |
| a scene            | `narration`    | `true` speaks the `steps`, or a list gives the text of each step             |
| a scene            | `audio`        | the name of the sound to play at each step, as many as `steps`               |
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
A step that no narration precedes waits until the text of the step before has had time to be read, a floor plus a time for each character, unless the story already waited longer.  
The wait holds the first time a step is reached, so a loop that follows runs at the pace of the story.  
A jump to a step does not wait.  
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
audio = ["voice1"]
````

## Voice

A scene speaks its steps through clips that `dkt narration record` records, as [narration](../01-commands/10-narration.md) tells.

| Written in a `[[scene]]`     | Spoken text                  | Files                                |
| ---------------------------- | ---------------------------- | ------------------------------------ |
| `narration = true`           | the texts of `steps`         | recorded by dkt                      |
| `narration = ["...", "..."]` | 1 text for each step         | recorded by dkt                      |
| `audio = ["voice1"]`         | none, the files are supplied | the names of `[sounds]`              |

A step loses its backticks and its runs of white space when it is spoken.  
`about`, `now` and the `say "text"` of a story are never spoken.  
The clip of step N of the scene KEY lies at `narration/STEM-KEY-N.EXT` beside the page.  
A step whose clip is not recorded yet has no voice, and the build reports it as `narration-missing`.

| The build stops on                                                                 |
| ---------------------------------------------------------------------------------- |
| `narration` and `audio` in the same scene                                          |
| a `narration` or `audio` list whose length differs from `steps`                    |
| a `narration` text that names a sound of `[sounds]` or an audio file               |
| an `audio` name that `[sounds]` does not hold                                      |
| a `narration` in a scene whose `key` holds other than letters, digits, `-` and `_` |

````markdown
[[scene]]
key = "run"
steps = ["The order reaches the counter.", "The counter picks an oven."]
narration = true
````
