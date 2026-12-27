# An HTTP client

Built as proposed on 2026-12-26. The library's own page is `nuni doc Http.Client`; this says how it came to be so, and what is left.

```nuni
import Http.Client as Client


type alias User =
    { id : Int, name : String }


user : Url -> Int -> Task Client.Error User
user api id =
    Client.get (Url.withPath [ "users", String.fromInt id ] api)
        |> Client.fetchJson


create : Url -> String -> { title : String, body : String } -> Task Client.Error { number : Int }
create api token issue =
    Client.post (Url.withPath [ "issues" ] api)
        |> Client.withHeader "Authorization" ("Bearer " ++ token)
        |> Client.withJson issue
        |> Client.withTimeout (Duration.seconds 5)
        |> Client.fetchJson


download : Url -> Path -> Task String ()
download url path =
    Client.get url
        |> Client.open Client.errorToString
            (\response ->
                response.body
                    |> Stream.mapError Client.errorToString
                    |> Stream.into (Sink.mapError File.errorToString (File.sink path))
            )
```

Many at once are `Stream.mapTask 8 (user api)`, and there is nothing new to learn for that.

## The module

It is `Http.Client`, beside the server's `Http`, as both have requests and responses and they are not the same.

```nuni
-- A request is a value. Nothing happens until it is sent.

get, post, put, patch, delete : Url -> Request
request : Http.Method -> Url -> Request

withHeader : String -> String -> Request -> Request
withQuery : List ( String, String ) -> Request -> Request
withJson : Encode a => a -> Request -> Request
withBody : String -> Bytes -> Request -> Request              -- its media type
withStream : String -> Stream String Bytes -> Request -> Request
withTimeout : Duration -> Request -> Request                  -- 30 seconds without
withLimit : Size -> Request -> Request                        -- 10 MB without

-- Sending it: the response as it comes, whatever its status, for as long as the task takes.

open : (Error -> x) -> (Response -> Task x a) -> Request -> Task x a

type alias Response =
    { status : Int
    , headers : List ( String, String )
    , url : Url                                               -- after redirects
    , body : Stream Error Bytes
    }

-- `Http.header "etag" response` reads a header, as it does of a request.

-- Short names over `open`, for what fits in memory. A status other than 2xx is an error.

fetchJson : Decode a => Request -> Task Error a
fetchWith : Json.Decode.Decoder a -> Request -> Task Error a  -- for JSON of another shape than the type
fetchText : Request -> Task Error String
fetchBytes : Request -> Task Error Bytes
send : Request -> Task Error ()

type Error
    = NotHttp Url                                             -- neither http nor https
    | NotConnected Net.Error
    | Untrusted String                                        -- the certificate
    | TimedOut
    | Broken String                                           -- the connection ended early, or what came is no HTTP
    | BadStatus { status : Int, headers : List ( String, String ), body : Bytes }
    | BadBody String                                          -- the JSON is not what the type says, and where
    | TooLarge Size

errorToString : Error -> String
```

`BadStatus` has the first 64 KB of the body, as that is where a server says what is wrong. `errorToString` gives the status and not the body,
which may have secrets.

## What it does by itself

- **Connections are used again**, for the same scheme, host and port. Each core has its own, and closes those unused for 15 seconds.
  A body that is not read to its end closes its connection, unless little is left.
- **Redirects** are followed, 10 at most. `Authorization` and `Cookie` do not go to another host, and https never leads to http. After 303, and
  after 301 and 302 to a `post`, it is a `get`, as browsers do. A body sent from a stream comes once, so 307 and 308 are then given as they are.
- **Certificates are always checked**, as `Tls` does.
- **Nothing is sent twice**, with one exception: if a connection used before turns out to be closed, and not a byte of an answer has come,
  a `get`, `put` or `delete` is sent again on a new one. Those do the same if done twice. A `post` never is, nor anything
  with a body from `withStream`, which comes once.
- **The time** is for all of a `fetch`. For `open` it is until the headers are there, and then for each wait for more, so a long download is no
  error and one that stands still is.
- **The limit** is for `fetch`; `open` has none. `send` reads what is little of a body it drops, and else closes the connection.
- **Cancelling** the task, as `Task.race` does, closes the connection.

## How it is built

In nuni, over `Tcp` and `Tls`, and with the parts of `Http` that read heads and chunks; both sides share them in a hidden module. A program
that uses it is linked with OpenSSL, also if it only asks http addresses, as an address is not known before it runs.

It is tested against a server in C that does what can go wrong (`tests/host/http_server.c`: ends early, lies about lengths, sends forever,
is slow), one in TLS, and by hand against real sites. How fast it is, beside Go's and curl, is in the [log](perf-log.md).

An idle connection belongs to its core's event loop, which closes it when the server does or its time is over. Its number changes when it
is given back, so a body that outlives its request reads nothing of the next one's.

[`watch`](../programs/watch) uses it: it asks a list of addresses whether they are up, and tells a webhook when one is not.

## Left out for now

- **Compressed answers.** They need zlib in every program with a client. Until then: `withHeader "Accept-Encoding" "gzip"`, and
  `Compress.decompressing` on the body.
- Forms and files in forms: with forms on the server's side, which come next.
- Reading live events (`text/event-stream`), which servers of language models send: soon, and `Stream.lines` does until then.
- Cookies kept between requests, proxies, HTTP/2.

## Decided

**A request takes a `Url`**, not a `String`: what is wrong with an address is found where it comes in, and `withPath` escapes what goes
into one. With `"https://api.example.com/users/" ++ name`, a name such as `../admin` asks for something else. An address written
in the program has to go through `Url.fromString` too.
