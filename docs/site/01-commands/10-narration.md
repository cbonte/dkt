# narration

Records the voice of slides and scenes, through a command or a speech server.

<!-- site: alias words="voice tts speech text-to-speech clip narration.lock record" -->

```
dkt narration list dkt.toml
dkt narration record dkt.toml
dkt narration record dkt.toml --dry-run
```

| Command  | Effect                                                                     |
| -------- | -------------------------------------------------------------------------- |
| `list`   | prints every clip as JSON: page, path, language, voice, text and state     |
| `record` | records the missing and stale clips, moves and deletes what the pages left |

1 voice speaks each clip.  
A clip has no dialogue and no names of speakers.  
A file that the author supplies with `audio` is never written by dkt.  
`dkt site` and `dkt serve` never record.

## Writing a narration

| Written on a `slide` or a `say` | Spoken text | File            |
| ------------------------------- | ----------- | --------------- |
| `narration`                     | the caption | recorded by dkt |
| `narration="text"`              | the text    | recorded by dkt |
| `audio=intro.mp3`               | none        | `intro.mp3`     |

```
<!-- site: slide narration caption="The oven heats up." -->
<!-- site: say narration="The oven heats up, degree by degree." caption="Baking" focus="oven" -->
<!-- site: slide audio=intro.mp3 caption="Welcome." -->
```

| Written in a `[[scene]]`     | Spoken text          | Files                   |
| ---------------------------- | -------------------- | ----------------------- |
| `narration = true`           | the texts of `steps` | recorded by dkt         |
| `narration = ["...", "..."]` | 1 text for each step | recorded by dkt         |
| `audio = ["voice1"]`         | none                 | the names of `[sounds]` |

[Slides](../04-widgets/04-slides.md) and [Animated scenes](../04-widgets/02-scenes.md) list what stops the build.

The text of `steps` and of a caption loses its backticks.  
Runs of white space become 1 space.  
`about`, `notes`, `now` and the `say "text"` of a story are never spoken.

## Files of the clips

A clip lies in a folder `narration` beside its page.

| Clip                         | File                         |
| ---------------------------- | ---------------------------- |
| the narration of slide N     | `narration/STEM-N-1.EXT`     |
| the K-th `say` of slide N    | `narration/STEM-N-(K+1).EXT` |
| step N of the scene KEY      | `narration/STEM-KEY-N.EXT`   |

STEM is the name of the page without its extension and without its language code.  
EXT comes from `format`.  
The first slide is the one before the first level 2 heading.  
A twin in the language CODE writes `narration/STEM-N-1.CODE.EXT`, as the twins of [a site in several languages](../03-site/01-properties.md#a-site-in-several-languages) do.

The site copies each clip that a page plays into a folder `narration` beside the page.  
A clip needs no `[[asset]]` entry.  
Its address ends in `?v=` and the first 10 hexadecimal digits of the SHA-256 of the file, so that a new recording is never read from a cache.  
A clip that has no file yet leaves its slide or its step without a voice.

## Settings

The `[narration]` table of the properties file says how the clips are recorded.

```toml
[narration]
engine = "http"
url = "http://localhost:11434/v1"
model = "tts-base"
format = "mp3"

[narration.voices]
en = "voice-id-en"
fr = "voice-id-fr"
```

| Key                  | Engine    | Value                                             |
| -------------------- | --------- | ------------------------------------------------- |
| `engine`             | both      | `http` or `command`                               |
| `url`                | `http`    | the base address of the server, ending in `/v1`   |
| `model`              | `http`    | the model that each request names                 |
| `command`            | `command` | the program and its arguments, as a list          |
| `format`             | both      | `mp3`, `opus`, `flac` or `wav`, `mp3` by default  |
| `[narration.voices]` | both      | 1 voice for each language code of the site        |

A site without `languages` is in `en`.  
A language of the site with no voice stops `dkt narration record`, which names it.  
`dkt.local.toml` beside the properties file may give `url` in a `[narration]` table, for the server of one machine.

```toml
[narration]
url = "http://192.0.2.10:8000/v1"
```

## Engine http

dkt sends `POST URL/audio/speech` with the JSON body of the OpenAI API.

| Field             | Value           |
| ----------------- | --------------- |
| `model`           | `model`         |
| `input`           | the spoken text |
| `voice`           | the voice       |
| `response_format` | `format`        |

A reply 200 is the audio of the clip.  
Another reply stops that clip, and dkt prints its status and the first 200 bytes of its body.  
The proxy, the redirects and the time limits are those of the `confluence` commands.

A token goes in `Authorization: Bearer`.  
It comes from the first source that has one.

| Order | Source                  | Holds                         |
| ----- | ----------------------- | ----------------------------- |
| 1     | `--token-file FILE`     | the token, on its first line  |
| 2     | `DKT_NARRATION_TOKEN`   | the token                     |
| 3     | `~/.netrc`, or `$NETRC` | the password of the host      |

A server that asks for no token needs none.  
A server without a token may be in clear `http` on any host.  
A token is sent in clear `http` only to the machine itself, as for `confluence`.

## Engine command

dkt runs the command once for each clip, from the folder of the properties file.  
Its standard input is 1 JSON object.

```json
{
  "text": "The oven heats up, degree by degree.",
  "language": "en",
  "voice": "voice-id-en",
  "format": "mp3",
  "out": "docs/site/02-bread/narration/.dough-3-2.mp3.part",
  "page": "docs/site/02-bread/dough.md",
  "clip": "docs/site/02-bread/narration/dough-3-2.mp3"
}
```

The command writes the audio to `out`, and exit status 0 means success.  
dkt then checks that `out` is not empty and starts with the signature of `format`.  
dkt moves `out` to `clip` only after that check.  
Another status leaves the clip as it was, prints the standard error of the command and goes on with the next clip.  
The clips are recorded 1 at a time.

The `http` engine writes its reply through the same check.

## The lock file

`narration.lock` lies beside the properties file and is kept under version control.

```toml
version = 1

[[clip]]
path = "docs/site/02-bread/narration/dough-3-2.mp3"
input = "sha256:4f1c..."
file = "sha256:9ab0..."
```

| Field   | Hash of                                                             |
| ------- | ------------------------------------------------------------------- |
| `input` | the spoken text, the language, the voice, the format and the engine |
| `file`  | the bytes of the audio file                                         |

The engine holds its `model` or its `command`.  
`url` is outside `input`, so that 2 machines with 2 servers share the lock.

| State    | Condition                                              |
| -------- | ------------------------------------------------------ |
| supplied | named by `audio`                                       |
| fresh    | in the lock, `input` and `file` match                  |
| missing  | recorded by dkt, no file                               |
| stale    | `input` differs from the lock                          |
| edited   | `file` differs from the lock, or the lock has no entry |

An edited clip that is also stale is reported as edited.

## Record

`record` writes the missing and the stale clips.

| Clip or file                                                   | `record`                                     |
| -------------------------------------------------------------- | -------------------------------------------- |
| missing or stale                                               | asks the engine for it                       |
| missing or stale, whose `input` is in the lock at another path | takes the file of that path, with no request |
| edited                                                         | leaves it and prints it                      |
| a file of the lock that no page names                          | deletes it with its entry                    |

A slide inserted before others renames their clips without a request to the engine.  
A file of the lock that no page names and that differs from the lock is kept, and its entry goes.  
A clip that failed is printed, the next one is recorded, and `record` ends with an error.

| Option              | Effect                                                      |
| ------------------- | ----------------------------------------------------------- |
| `--only PATTERN`    | records the clips of the pages that match, and deletes none |
| `--dry-run`         | prints what it would record, move and delete                |
| `--force`           | writes the edited clips again                               |
| `--token-file FILE` | reads the token of the `http` engine                        |

A pattern is the path of a page, or a path with 1 `*` that stays in one folder, such as `docs/site/02-bread/*.md`.  
`--only` can be given several times.

## Build and lint

| Rule                | Reported when                                 | Build                              |
| ------------------- | --------------------------------------------- | ---------------------------------- |
| `narration-missing` | a clip that dkt records has no file           | the slide or the step has no voice |
| `narration-stale`   | a clip is stale                               | the old file plays                 |
| `narration-edited`  | a clip is edited                              | the file plays                     |
| `narration-signs`   | a spoken text holds a sign that a voice reads | the build goes on                  |

The signs are `/ \ _ { } [ ] < > = | * # @ ~ ^`, an arrow and an ellipsis.  
`dkt site` reports each rule and goes on.  
A rule in `enable` of `[lint]`, such as `enable = ["narration-missing"]`, stops the build instead, as `i18n-missing` does.  
`disable` in `[lint]` leaves a rule out of the report.  
`dkt lint` reports the same rules, as [lint](06-lint.md) tells.
