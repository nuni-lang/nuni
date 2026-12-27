# An HTTP client

A proposal of 2026-12-26; nothing is built. The types and the examples have been checked by the compiler, with empty functions.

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

header : String -> { message | headers : List ( String, String ) } -> Maybe String

-- Short names over `open`, for what fits in memory. A status other than 2xx is an error.

fetchJson : Decode a => Request -> Task Error a
fetchText : Request -> Task Error String
fetchBytes : Request -> Task Error Bytes
send : Request -> Task Error ()

type Error
    = NotHttp Url                                             -- neither http nor https
    | NotConnected Tcp.Error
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

- **Connections are used again**, for the same scheme, host and port. Each core has its own, and closes those unused for some seconds.
  A body that is not read to its end closes its connection, unless little is left.
- **Redirects** are followed, 10 at most. `Authorization` and `Cookie` do not go to another host, and https never leads to http. After 303, and
  after 301 and 302 to a `post`, it is a `get`, as browsers do. A body sent from a stream comes once, so 307 and 308 are then given as they are.
- **Certificates are always checked**, as `Tls` does.
- **Nothing is sent twice**, with one exception: if a connection used before turns out to be closed, and not a byte of an answer has come,
  a `get`, `put` or `delete` is sent again on a new one. Those do the same if done twice. A `post` never is.
- **The time** is for all of a `fetch`. For `open` it is until the headers are there, and then for each wait for more, so a long download is no
  error and one that stands still is.
- **Cancelling** the task, as `Task.race` does, closes the connection.

## How it is built

In nuni, over `Tcp` and `Tls`, and with the parts of `Http` that read heads and chunks; both sides share them in a hidden module. A program
that uses it is linked with OpenSSL, also if it only asks http addresses, as an address is not known before it runs.

It will be tested against our own server, against one in C that does all that can go wrong (ends early, lies about lengths, sends forever, is
slow), and against real sites by hand. For speed it is compared with Go's client and with curl: requests per second over 1 and 64
connections, and a download of 1 GB.

A program goes with it, as with everything here: `watch`, which asks a list of addresses whether they are up, on a schedule, and tells a
webhook when one is not.

## Left out for now

- **Compressed answers.** They need zlib in every program with a client. Until then: `withHeader "Accept-Encoding" "gzip"`, and
  `Compress.decompressing` on the body.
- Forms and files in forms: with forms on the server's side, which come next.
- Reading live events (`text/event-stream`), which servers of language models send: soon, and `Stream.lines` does until then.
- Cookies kept between requests, proxies, HTTP/2.

## To decide

**Whether a request takes a `Url` or a `String`.** Above it is a `Url`, as the library prefers the specific type. What is wrong with an address
is found where it comes in, and `withPath` escapes what goes into one: with `"https://api.example.com/users/" ++ name`, a name such as
`../admin` asks for something else. The price is that an address written in the program has to be read too:

```nuni
main =
    case Env.get "API_URL" |> Maybe.andThen Url.fromString of
        Nothing ->
            Task.fail "API_URL has to be an address, as https://api.example.com"

        Just api ->
            ...
```

With a `String`, `Client.get "https://example.com"` is one line, and `Error` has a `BadUrl` for later.
