# dkt confluence

Exports the pages of a site and checks the access to Confluence.

```
dkt confluence check dkt.toml
dkt confluence export dkt.toml -o confluence
```

| Command  | Effect                                               |
| -------- | ---------------------------------------------------- |
| `check`  | tells the account, the space and the parent page     |
| `export` | writes the pages to a directory and makes no request |

## Settings

The `[confluence]` table of the properties file says which Confluence and which space.

| Key      | Meaning                                             |
| -------- | --------------------------------------------------- |
| `url`    | the address of Confluence, with its context path    |
| `space`  | the key of the space                                |
| `parent` | the identifier of a page of the space               |
| `kind`   | `cloud`, or `datacenter` for Confluence Data Center |

```
[confluence]
url = "https://example.atlassian.net/wiki"
space = "DOC"
parent = "123456"
```

## Credentials

The commands read the credentials from the first source that has them.

| Order | Source                  | Holds                                   |
| ----- | ----------------------- | --------------------------------------- |
| 1     | `--token-file FILE`     | the token, on its first line            |
| 2     | `DKT_CONFLUENCE_TOKEN`  | the token                               |
| 3     | `~/.netrc`, or `$NETRC` | the account and the token of the host   |
| 4     | a prompt                | what is missing, the token without echo |

`DKT_CONFLUENCE_USER` holds the account.  
Confluence Cloud needs an account and an API token.  
Confluence Data Center needs a personal access token.  
The prompt appears only on a terminal.

A secret is never written to a file and never printed.  
An error message shows the secret as `***`.

## Connection

| Rule              | Effect                                                 |
| ----------------- | ------------------------------------------------------ |
| address           | `https`, or `http` on the machine itself               |
| proxy             | read from the environment                              |
| redirect          | followed, with the credentials kept on the same host   |
| answer 429 or 503 | the request waits for the time given and is sent again |
| requests          | kept apart by a short delay                            |

## Check

`check` reads the account, the space and the parent page.  
It stops when the account may not create pages in the space.

```
account  Me (acc-1)
space    DOC Documentation
create   yes
parent   123456 "Home"
```

## Export

`export` reads the site as `dkt site` does and writes the pages to a directory.  
It makes no request.

| Path            | Holds                                     |
| --------------- | ----------------------------------------- |
| `manifest.json` | the pages, their parents and their hashes |
| `pages/`        | the storage format of each page           |
| `attachments/`  | the images of each page                   |

`dkt confluence export` clears the directory first, if it made it.

| In the site                | In Confluence                       |
| -------------------------- | ----------------------------------- |
| a section                  | a page with a list of its children  |
| a page of a section        | a child of the page of the section  |
| a page outside any section | a page under the root               |
| a link to another document | a link to its page, with its anchor |
| an image of a file         | an attachment of the page           |
| a hidden page              | no page                             |

The title of a page is unique in a space.  
`export` stops when 2 pages have the same title, and the `title` of a `[[page]]` sets the one to change.

Each page has a `hash` in the manifest.  
It changes when the body or an attachment changes.

The conversion of a page is described in [convert](convert.md#confluence).
