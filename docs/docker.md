# dkt in a container

An image holds dkt and a shell, and nothing else.
It is made for the CI of a site, and for a machine that has no Rust.

```
docker run --rm -v "$PWD":/work ghcr.io/cbonte/dkt site dkt.toml -o public
```

The entrypoint is `dkt`, so the arguments are the ones of the command.
The working folder is `/work`.

## Tags

| Tag      | Holds                              |
| -------- | ---------------------------------- |
| `X.Y.Z`  | the release of that version        |
| `X.Y`    | the last release of that line      |
| `latest` | the last release                   |

An image is built for `linux/amd64` and `linux/arm64`.
It weighs about 17 MB.

## Files

The image runs as root.
Files written to a mounted folder belong to root.
`--user` gives them to a user:

```
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD":/work \
  ghcr.io/cbonte/dkt site dkt.toml -o public
```

## GitHub Actions

A step runs the image:

```
- uses: actions/checkout@v4
- run: docker run --rm --user "$(id -u):$(id -g)" -v "$PWD":/work ghcr.io/cbonte/dkt lint docs
```

A job can run in the image:

```
jobs:
  docs:
    runs-on: ubuntu-latest
    container:
      image: ghcr.io/cbonte/dkt
      options: --entrypoint ""
    steps:
      - uses: actions/checkout@v4
      - run: dkt site dkt.toml -o public
```

## GitLab CI

An empty entrypoint lets the runner start a shell:

```
docs:
  image:
    name: ghcr.io/cbonte/dkt
    entrypoint: [""]
  script:
    - dkt lint docs
    - dkt site dkt.toml -o public
  artifacts:
    paths:
      - public
```

## What is not in it

| Missing  | What it changes                                  |
| -------- | ------------------------------------------------ |
| a pager  | `dkt cat` writes to the output, with no pager    |
| `git`    | a job that needs it installs it with `apk add`   |

## Build

```
docker build -t dkt .
```

The `Dockerfile` builds dkt on Alpine, in a static binary.
The image is that binary on Alpine, with the licences under `/usr/share/licenses/dkt`.
