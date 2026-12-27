# tally

Counts who visits a site and shows it on one page: a small [GoatCounter](https://www.goatcounter.com), one program and one
SQLite file. No cookies, and nothing about a single visitor is ever written down.

## Run it

```
nuni build --release programs/tally -o tally
TALLY_PASSWORD=... ./tally 8080 tally.db
```

Put this on every page that is to be counted, with the address of the server:

```html
<script async src="https://stats.example.com/count.js"></script>
```

The dashboard is at `/`. The server speaks HTTP only, so in public it belongs behind a proxy that does TLS, such as Caddy or
nginx.

| Setting | Means |
|---|---|
| `TALLY_PASSWORD` | the password of the dashboard; needed. Whoever is signed in has to do so again when the program starts anew |
| `--host` or `TALLY_HOST` | the address to listen on, `127.0.0.1` if not given |
| `--behind-proxy` or `TALLY_BEHIND_PROXY` (`1`) | behind a proxy with TLS: visitors' addresses come from the last of `X-Forwarded-For`, and the session's cookie is only sent over TLS. Without a proxy anybody could write that header, so leave it out |
| `--utc-offset` or `TALLY_UTC_OFFSET` | where a day starts, in hours: `-3`. A change is for what comes, not for what was counted. No summer time |

It writes what it has once a second, and when it is stopped with Ctrl-C or SIGTERM. A crash loses the last second.

## The script

It leaves out itself on `localhost` (unless the tag has `data-local`). A link with `?ref=` or `?utm_source=` tells where the
visitor came from. With `data-manual` it counts only what the page asks for, as one that changes without loading does:

```js
window.tally.count("/some/path")
```

## What is counted

- A **view** each time a page is opened. A **visitor** once a day, for the site and for each page. Over many days they add up,
  so somebody who comes each day of a week is 7.
- Who is who is told by the address and the browser's name for itself. Of both only a number made from them stays, in memory,
  until the day ends or the program does. Whoever comes again after a restart counts again.
- At most so much that memory has a bound: 2,000,000 visitors and pages of visitors a day, then only views; and 300,000 hits
  that wait to be written, then the answer is 503.
- Of a link only the site it was on; the browser, the system and the size of the window (phone, tablet, computer), without
  versions.
- Not: programs that say what they are, browsers driven by a program, countries (that needs a database of addresses).

One database is for one site. Whoever can reach `/count` can send what they like, as with every such counter.
