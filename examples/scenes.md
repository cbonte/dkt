# Scene examples

4 complete scenes, each with its drawing and its story.  
The files sit in the `scenes` folder next to this page, and [the reference](../docs/scenes.md) lists every key and command.  
Play a scene, pause it, step through it with Next, or click a part of the drawing.  
The Sound button gives the first 2 scenes a soft and an arcade sound, and the road makes its own sounds.

## A packet crosses a network

A laptop sends a packet to a server through 6 routers.  
The second scene breaks a link and the packet finds another way.  
With the sound on, a voice tells each step and the scene waits for it to finish.

```scenes
source = true
figure = "scenes/network.svg"
soundtheme = "soft"
program = "scenes/network.scenes"
title = "A packet crosses a network"
eyebrow = "Example"
caption = "Network"
hint = "The envelope is the packet. A router lights up while the packet passes it."

[sounds]
direct1 = "scenes/narration/direct1.mp3"
direct2 = "scenes/narration/direct2.mp3"
direct3 = "scenes/narration/direct3.mp3"
direct4 = "scenes/narration/direct4.mp3"
reroute1 = "scenes/narration/reroute1.mp3"
reroute2 = "scenes/narration/reroute2.mp3"
reroute3 = "scenes/narration/reroute3.mp3"
reroute4 = "scenes/narration/reroute4.mp3"
reroute5 = "scenes/narration/reroute5.mp3"

[camera]
below = 560
margin = 40
duration = 700

[inlay]
pad = [62, 62]
below = 560
title = [[8, 8, 270, 78]]
step = [[8, 345, 380, 556]]
now = [[620, 345, 992, 556]]
note = [[620, 345, 992, 556]]

[[scene]]
key = "direct"
narration = ["direct1", "direct2", "direct3", "direct4"]
name = "Direct path"
title = "The direct path"
about = "A packet goes from the laptop to the server. Each router reads where it must go and passes it to the next one."
steps = [
  "A laptop has a packet for the server, and 6 routers lie between them.",
  "The laptop hands the packet to router R1.",
  "Each router reads the destination and forwards the packet to the next one, here R3 then R5.",
  "The last router delivers the packet to the server.",
]
now = ["Waiting to send", "Leaving the laptop", "Crossing the routers", "Delivered"]
rows = [{ label = "Route" }]
done = "Delivered"

[[scene]]
key = "reroute"
narration = ["reroute1", "reroute2", "reroute3", "reroute4", "reroute5"]
name = "A link fails"
title = "A link fails"
about = "The link between R3 and R5 fails while the packet is on its way. R3 sends the packet down to R4 and R6 instead."
steps = [
  "Same packet, same destination, but the link between R3 and R5 is about to fail.",
  "The packet reaches R3 through R1.",
  "R3 finds that the link to R5 is down and looks for another way.",
  "R3 sends the packet down to R4, then to R6.",
  "R6 delivers the packet to the server by the other side.",
]
now = ["Waiting to send", "Crossing R1 and R3", "R3 finds a link down", "Taking the other way", "Delivered"]
rows = [{ label = "Route" }]
done = "Delivered"
```

The links, the laptop and the server carry a `data-name` in the drawing, and the story finds them with `named`.  
The packet is a sprite, an envelope kept in the `defs` of the drawing and copied by `sprite`.  
The routers carry `data-track`, so a tracked move lights each router and calls `report`.  
The story names the router in the Now line.  
In a column narrower than 560 pixels, the camera of the first scene frames the part of the network where the packet goes, and `camera` names that part.  
The cross on the broken link is a sprite too, so leaving the scene removes it.  
The source below shows the block, the story and the drawing.

## A cache

A client asks for items.  
A cache keeps copies of a few of them in fast slots and the database holds all of them.

```scenes
source = true
figure = "scenes/cache.svg"
soundtheme = "arcade"
program = "scenes/cache.scenes"
title = "A cache in front of a database"
eyebrow = "Example"
caption = "Cache"
hint = "A request that the cache can answer never reaches the database."

[labels]
source = "Part"

[inlay]
pad = [50, 70]
below = 560
title = [[8, 4, 360, 120]]
step = [[8, 345, 380, 556]]
now = [[620, 345, 992, 556]]
note = [[620, 345, 992, 556]]

[[sources]]
key = "client"
name = "Client"
text = "Asks for items, one request at a time."
color = "#3b82c4"

[[sources]]
key = "cache"
name = "Cache"
text = "Keeps a copy of the answers it has seen in a few fast slots. A request it can answer never reaches the database."
color = "#b07d08"

[[sources]]
key = "database"
name = "Database"
text = "Holds every item. It answers every request it receives, but slowly."
color = "#7d7c6e"

[[scene]]
key = "hit"
name = "A hit"
title = "The cache holds the item"
about = "When the cache already holds an item, it answers at once and the database is not asked."
steps = [
  "The cache already holds 2 items, 7 and 12.",
  "A client asks for item 7, and the request reaches the cache.",
  "The cache finds item 7 and answers at once, without the database.",
]
now = ["A cache with 2 items", "Asking for item 7", "Answered by the cache"]
rows = [{ label = "Hits / misses" }]
keep = true

[[scene]]
key = "miss"
name = "A miss"
title = "The cache does not hold the item"
about = "When the cache has no copy, the request goes on to the database, which is slow. The answer comes back through the cache, which keeps a copy."
steps = [
  "The cache holds 2 items, but not item 9.",
  "A client asks for item 9, and the request reaches the cache.",
  "The cache has no copy, so it passes the request to the database.",
  "The database reads the item, which is slow.",
  "The answer comes back through the cache, which keeps a copy, and reaches the client.",
]
now = ["A cache with 2 items", "Asking for item 9", "Not in the cache", "Reading the database", "Answer on its way back"]
rows = [{ label = "Hits / misses" }]
keep = true

[[scene]]
key = "twice"
name = "Asked twice"
title = "The same item asked twice"
about = "The first request for an item goes all the way to the database. The second one is answered by the cache alone, which is what a cache is for."
steps = [
  "Item 9 is asked twice in a row, and the cache does not hold it yet.",
  "The first request for item 9 reaches the cache.",
  "It is not there, so the request goes on to the database.",
  "The database reads the item, which is slow.",
  "The answer returns through the cache, which keeps a copy, to the client.",
  "The second request for item 9 reaches the cache.",
  "The cache answers at once, and the database is not asked.",
]
now = ["A cache with 2 items", "First request for item 9", "Not in the cache", "Reading the database", "Keeping a copy", "Second request for item 9", "Answered by the cache"]
rows = [{ label = "Hits / misses" }]
keep = true
```

Each part of the drawing is a source with a few lines of text, so a click on it opens a box.  
The copies in the cache are drawn by the story, with functions that the 3 scenes share.  
The source below shows the block, the story and the drawing.

## The solar system

The nearer a planet is to the Sun, the faster it turns.  
Click an orbit to read about its planet.

```scenes
source = true
figure = "scenes/solar.svg"
program = "scenes/solar.scenes"
title = "The planets around the Sun"
eyebrow = "Example"
caption = "Solar system"
hint = "The orbits are not to scale."

[labels]
source = "Planet"

[inlay]
pad = [150, 150]
below = 560
title = [[138, 8, 400, 78]]
step = [[138, 350, 430, 512]]
now = [[580, 350, 862, 512]]
note = [[580, 350, 862, 512]]

[[sources]]
key = "mercury"
name = "Mercury"
text = "The nearest planet to the Sun. One orbit takes 88 days."
color = "#9aa0a6"

[[sources]]
key = "venus"
name = "Venus"
text = "The second planet. One orbit takes 225 days."
color = "#d9a441"

[[sources]]
key = "earth"
name = "Earth"
text = "Our planet. One orbit takes 365 days, which makes 1 year."
color = "#3b82c4"

[[sources]]
key = "mars"
name = "Mars"
text = "The fourth planet. One orbit takes 687 days, almost 2 years."
color = "#c1502e"

[[scene]]
key = "year"
name = "One year"
title = "What happens in 1 year"
about = "In the time that the Earth makes 1 turn around the Sun, the nearer planets make more than 1 turn and the farther ones make less."
steps = [
  "The Sun and the orbits of 4 planets. A year of the Earth lasts 6 seconds in this scene.",
  "The Earth makes 1 turn around the Sun, and that is 1 year.",
  "In the same year Mercury, much nearer, makes a little more than 4 turns.",
  "Venus makes about 1.6 turns, and Mars, farther away, only about half a turn.",
]
now = ["Planets at rest", "The Earth turns once", "Mercury turns more than 4 times", "Venus 1.6 turns, Mars half a turn"]
keep = true

[[scene]]
key = "race"
name = "A lap each"
title = "A lap each"
about = "Each planet makes 1 turn at its real pace compared with the Earth. The nearest one is home first, and the farthest one needs almost 2 years."
steps = [
  "4 planets at the start of their orbits, side by side.",
  "Each planet makes 1 turn, as fast as it really does compared with the Earth.",
  "Mercury has finished after 88 days. Venus follows after 225 days, then the Earth after 365 days.",
  "Mars, the farthest, needs 687 days, almost 2 years.",
]
now = ["At the start", "Racing around the Sun", "Mercury, Venus and the Earth are home", "Mars finishes last"]
keep = true
```

The figure holds the Sun and the orbits, and each orbit is a circle with a `data-name`.  
A planet is a dot that starts where its orbit starts, and it moves along that circle with `move` and `along`.  
The speed comes from `lengthOf` the orbit, and `laps` gives the number of turns, with a fraction.  
`async` runs the 4 moves at the same time, and the main story goes on to narrate the steps while they turn.  
`await` waits until a planet is home.  
The source of this scene is under the figure.

## A road in pseudo 3D

The road of an arcade race, as the games of the 1980s drew it.  
The story redraws the road at each frame, with its bends and its hills.

```scenes
source = true
figure = "scenes/road.svg"
style = "scenes/road.css"
program = "scenes/road.scenes"
title = "A road in pseudo 3D"
eyebrow = "Example"
caption = "Road"
hint = "In the Drive scene, click the picture, then use the arrow keys. The Sound button turns the engine on."

[sounds]
crash = "scenes/crash.wav"

[inlay]
pad = [0, 0]
below = 560
title = [[8, 8, 250, 70]]
step = [[8, 372, 310, 512]]
now = [[330, 372, 632, 512]]
note = [[330, 372, 632, 512]]

[[scene]]
key = "watch"
name = "Watch"
sound = true
title = "A flat drawing that looks deep"
about = "The road is a list of 56 strips. Each strip is lower and wider than the one above it, the story moves it up or down for the hills, and it draws them again at each frame."
steps = [
  "The car waits on a straight road.",
  "The car speeds up. The bands of colour move toward the bottom of the picture, faster as they get nearer, and the road rises and falls.",
  "A bend to the right. Each strip is moved a bit more to the side than the one before, and the mountains slide the other way.",
  "A bend to the left, with the same rule.",
  "The car slows down and stops.",
]
now = ["Waiting", "Speeding up", "Bend to the right", "Bend to the left", "Slowing down"]
rows = [{ label = "Speed" }]
done = "Stopped"

[[scene]]
key = "drive"
name = "Drive"
title = "Drive it yourself"
sound = true
about = "Click the picture, then drive with the arrow keys: up to speed up, down to brake, left and right to steer. Bends push the car to the outside, the grass slows it down, and a car that you touch takes most of your speed."
steps = [
  "The car waits on the starting line.",
  "Drive as far as you can, and pass the other cars without touching them.",
]
now = ["Ready", "Driving"]
rows = [{ label = "Speed" }, { label = "Time" }, { label = "Hits" }]
```

The story computes the strips from a distance `d`: a strip at `d` has the height `horizon + height / (1 + d * slope)` and the same factor gives its width.  
The bend adds a side shift that grows from strip to strip, and the trees follow the same shift.  
A hill moves each strip up or down by its height, and a strip that lies behind the crest of a hill is not drawn.  
`sin`, `cos` and `sqrt` come with the language, and `clock()` gives the time that a loop needs to move at the same speed on every screen.  
The Drive scene reads the arrow keys with `key("left")` and the 3 others: `"right"`, `"up"` and `"down"`.

The sound turns on the first time the Watch or the Drive scene starts, and the Sound button turns it off.  
The engine is a voice, `hum("engine", pitch, volume)`, called at each frame with a pitch that follows the speed and drops back at each gear.  
The wind and the gravel are voices of noise, `hiss("wind", volume, pitch)`.  
A crash plays `sound("crash")`, a recording that the block names in its `[sounds]` table, and the start of the Drive scene plays 2 notes with `tone`.  
The source below shows the block, the story and the drawing.
