# What needs C

The plan of 2026-12-26. `Crypto` is built, the rest is not. First comes what only C can do, then what nuni can do itself.

## What was decided

- A package has no C. What needs it is part of nuni, in `nuni/core`, and linked only into the programs that use it.
- An API starts as small as is useful and grows when a program needs more.
- TLS is the system's OpenSSL, so its fixes come with the system's. A program with TLS needs it installed, to build and to run.
- Hashes, passwords and compression are small C sources, in `runtime/vendor` or our own, linked as SQLite is, so a program that only hashes
  does not need OpenSSL.
- What not every program needs is a package of its own in `nuni-lang`, written in nuni.

## 1. `Crypto`: built

```nuni
module Crypto exposing (sha1, sha256, sha512, hmacSha256, pbkdf2Sha256, equal, hashPassword, checkPassword)

sha1 : Bytes -> Bytes                      -- only for protocols that ask for it, as WebSocket does
sha256 : Bytes -> Bytes
sha512 : Bytes -> Bytes
hmacSha256 : Bytes -> Bytes -> Bytes       -- the key first
pbkdf2Sha256 : { salt : Bytes, rounds : Int, length : Int } -> Bytes -> Bytes  -- how PostgreSQL logs in

equal : Bytes -> Bytes -> Bool             -- takes as long wherever they differ

hashPassword : String -> Task x String     -- Argon2id, with its salt and settings in the text
checkPassword : String -> String -> Task x Bool  -- the hash first
```

A password takes 13 ms and 19 MB on purpose (what OWASP recommends), so it is a `Task` on a thread of its own and no request waits
for it. The settings are in the text, so they can grow and old passwords still work. The rest is an ordinary call. `Random.bytes` already gives bytes fit for keys.

The hashes are in `runtime/src/crypto.c`, with the processor's instructions for them, or AVX2 for SHA-512, where it has them:
SHA-1 and SHA-256 are as fast as OpenSSL's assembly, SHA-512 takes 1.07 times as long ([log](perf-log.md)). Argon2 is
[Monocypher](../runtime/vendor/monocypher/README.md)'s, as fast as the reference one.

Later: encryption (ChaCha20-Poly1305) and signatures (Ed25519), which Monocypher has, with the first program that needs them.

## 2. `Tls`: built

```nuni
module Tls exposing (connect, secure, Error(..), errorToString)

connect : { host : String, port : Int } -> (Error -> x) -> (Tcp.Connection -> Task x a) -> Task x a

{-| Go on in TLS over an open connection, as PostgreSQL and mail servers do. The text is the host's name. -}
secure : String -> (Error -> x) -> (Tcp.Connection -> Task x a) -> Tcp.Connection -> Task x a

type Error
    = NotConnected Tcp.Error
    | Untrusted String   -- the certificate: expired, of another host, of nobody known
    | Failed String
```

`connect` has the shape of `Tcp.connect` and gives the same `Connection`, so what works over TCP works over TLS. Certificates
are always checked, against those the system trusts; there is no switch to turn it off. TLS 1.2 is the oldest spoken.

It is below the descriptors (`runtime/src/tls.c`): where the runtime reads and writes one, OpenSSL does if it has TLS. So
streams, limits, cancelling and use from other cores are as without it. A connection that ends without the server's word that nothing more
comes is an error, `Stream.Closed`. It is about as fast as OpenSSL used from C ([log](perf-log.md)).

Later: `Tls.listen` and HTTPS in `Http.serve`. Until then a server stands behind a proxy, as most do.

## 3. `Gzip`

```nuni
module Gzip exposing (compress, decompress)

compress : Bytes -> Bytes
decompress : Int -> Bytes -> Maybe Bytes   -- at most so many bytes; Nothing if there are more or it is not gzip
```

The limit has to be given because a small file can unpack to one that fills the memory. Later: the same for a `Stream`, and zstd.

## 4. `Task.compute`

```nuni
compute : (() -> a) -> Task x a
```

A long calculation on another core, while the server's other requests go on.

## 5. Functions in modules there are

```nuni
File.sync : String -> Task Error ()             -- back when it is on the disk
File.truncate : Int -> String -> Task Error ()
File.watch : String -> Stream Error String      -- the path of each change in a directory

Tcp.addresses : String -> Task Error (List String)  -- of a host's name

Console.size : () -> Maybe { columns : Int, rows : Int }  -- Nothing if it is no terminal
Console.readSecret : Task x (Maybe String)      -- a line that is not shown
```

## 6. Other sockets

```nuni
module Udp exposing (Socket, Packet, open)

type alias Packet =
    { host : String, port : Int, content : Bytes }

type alias Socket =
    { input : Stream Stream.Error Packet, output : Sink Stream.Error Packet }

open : { host : String, port : Int } -> (Tcp.Error -> x) -> (Socket -> Task x a) -> Task x a
```

```nuni
Tcp.listenAt : { path : String, limit : Int } -> (Connection -> Task Never ()) -> Task Error ()
Tcp.connectAt : String -> (Error -> x) -> (Connection -> Task x a) -> Task x a
```

The last two are for sockets that are files (Unix sockets), as local databases have.

## Then, in nuni

In `nuni/core`: `Time`, which gets a proposal of its own; hex and base64; URLs; paths; the HTTP client; cookies, forms and
escaping HTML; `List.find`, `List.unique`, `List.groupBy`; `Ord Bool`.

As packages of `nuni-lang`: `parser`, `cli`, `csv`, `toml`, `markdown`, `html`, `log`, `uuid`, `websocket`, `redis`, `postgres`,
`jwt`, `oauth`, `smtp`, `s3`.

`Time` is to be as complete as JavaScript's Temporal: moments, dates and times without a zone, dates and times in a zone, and
durations are each a type, so that they cannot be confused.
