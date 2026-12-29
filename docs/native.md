# What needs C

The plan of 2026-12-26; what is built says so. First comes what only C can do, then what nuni can do itself.

## What was decided

- A package has no C. What needs it is part of nuni, in `nuni/core`, and linked only into the programs that use it.
- What can be large has a version for streams, which its documentation shows first. One for whole data is there only if it is a plain
  function of a value, made of the same parts unless there is a faster way. Reading all of a file or a connection is a short name for
  collecting its stream.
- An API starts as small as is useful and grows when a program needs more.
- TLS is the system's OpenSSL, so its fixes come with the system's. A program with TLS needs it installed, to build and to run.
- Hashes, passwords and compression are small C sources, in `runtime/vendor` or our own, linked as SQLite is, so a program that only hashes
  does not need OpenSSL.
- What not every program needs is a package of its own in `nuni-lang`, written in nuni.

## 1. `Crypto`: built

```nuni
module Crypto exposing (Hash, sha256, sha512, sha1, hmacSha256, hashing, hash, equal, Password, PasswordHash, hashPassword, checkPassword, pbkdf2Sha256)

sha256 : Hash
sha512 : Hash
sha1 : Hash                                -- only for protocols that ask for it, as WebSocket does
hmacSha256 : Bytes -> Hash                 -- with this key

hashing : Hash -> Stream x Bytes -> Task x Bytes
hash : Hash -> Bytes -> Bytes

pbkdf2Sha256 : { salt : Bytes, rounds : Int, length : Int } -> Bytes -> Bytes  -- how PostgreSQL logs in

equal : Bytes -> Bytes -> Bool             -- takes as long wherever they differ

hashPassword : Password -> Task x PasswordHash     -- Argon2id, with its salt and settings in the hash
checkPassword : Password -> PasswordHash -> Task x Bool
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
    = NotConnected Net.Error
    | Untrusted String   -- the certificate: expired, of another host, of nobody known
    | Failed String
```

`connect` has the shape of `Tcp.connect` and gives the same `Connection`, so what works over TCP works over TLS. Certificates
are always checked, against those the system trusts; there is no switch to turn it off. TLS 1.2 is the oldest spoken.

It is below the descriptors (`runtime/src/tls.c`): where the runtime reads and writes one, OpenSSL does if it has TLS. So
streams, limits, cancelling and use from other cores are as without it. A connection that ends without the server's word that nothing more
comes is an error, `Stream.Closed`. It is about as fast as OpenSSL used from C ([log](perf-log.md)).

Later: `Tls.listen` and HTTPS in `Http.serve`. Until then a server stands behind a proxy, as most do.

## 3. `Compress`: built

```nuni
module Compress exposing (Format, gzip, deflate, zlib, zstd, compress, decompress, compressing, decompressing, Error(..), errorToString)

compress : Format -> Bytes -> Bytes
decompress : Format -> Size -> Bytes -> Result Error Bytes    -- at most so much

compressing : Format -> Stream x Bytes -> Stream x Bytes
decompressing : Format -> (Error -> x) -> Stream x Bytes -> Stream x Bytes

type Error = Damaged | CutShort | TooLarge
```

A format is a value, so the same four functions work with each, and a program has only the C of those it uses. `decompress` has a
limit because a small file can become one that fills the memory; a stream comes in pieces of 64 KB, and `Stream.limit` is for one.

gzip, zlib and deflate are [libdeflate](../runtime/vendor/libdeflate/README.md)'s for whole data and
[zlib-ng](../runtime/vendor/zlib-ng/README.md)'s in streams, zstd is [its own library's](../runtime/vendor/zstd/README.md)
(`runtime/src/compress.c`). It is as fast as those from C ([log](perf-log.md)). The first build that uses it takes about 30 seconds, for
compiling them.

Later: brotli when HTTP needs it, levels, and compressed answers from `Http.serve`.

## 4. `Archive`: built

Many files in one: tar and ZIP, written in nuni over `Compress`, but for the CRC-32 of a ZIP, which is libdeflate's.

```nuni
module Archive exposing (File, file, fromDisk, tar, zip, readTar, Zip, openZip, files, content, Error(..), errorToString)

type alias File =
    { name : String, size : Size, modified : Instant }

-- Writing: each file with its content, as a stream. A tar needs the size first; a ZIP does not look at it.
tar : (Error -> x) -> Stream x ( File, Stream x Bytes ) -> Stream x Bytes
zip : (Error -> x) -> Stream x ( File, Stream x Bytes ) -> Stream x Bytes

file : String -> Bytes -> ( File, Stream x Bytes )
fromDisk : String -> Path -> Task Error ( File, Stream Error Bytes )   -- its name, then its path

-- Reading a tar: from the first file to the last, as it comes.
readTar : (Error -> x) -> (File -> Stream x Bytes -> Task x ()) -> Stream x Bytes -> Task x ()

-- Reading a ZIP: any file, in any order, from one on the disk.
openZip : Path -> (Error -> x) -> (Zip x -> Task x a) -> Task x a
files : Zip x -> List File
content : File -> Zip x -> Stream x Bytes

type Error = NotOpened File.Error | Damaged String | Unsafe String | Failed String
```

- `readTar` gives each file to a function, not a stream of files: the content is on the way past, so it can be read only then. What the function
  leaves unread is skipped.
- A name that leads out of where it is unpacked (`/etc/passwd`, `../../x`) is an error, `Unsafe`. So unpacking to a directory is
  safe without a thought. Links, devices and directories are skipped,
  so an empty directory is not seen, and whether a file is a program is not kept.
- Every file of a ZIP is checked against its CRC-32, and each is packed with deflate. Files above 4 GB work in both. ZIPs with passwords do not.
- The times of a ZIP are in no zone, unless it has them in UTC too, as those made here do. Others are taken to be UTC.
- For parts of a file there is `File.streamFrom : { from : Size, length : Size } -> Path -> Stream Error Bytes`, which a server that answers
  for a part of one needs too.

## 5. `Task.compute`

Built: [parallel](parallel.md).

```nuni
compute : (() -> a) -> Task x a
```

A long calculation on another core, while the server's other requests go on.

## 6. Functions in modules there are

Built.

```nuni
File.sync : Path -> Task Error ()               -- back when it is on the disk
File.truncate : Size -> Path -> Task Error ()
File.replace : Path -> String -> Task Error ()                    -- the old text or the new one, never half of it; replaceBytes too
File.copy : { from : Path, to : Path } -> Task Error ()
File.removeAll : Path -> Task Error ()                            -- with all that is in it
File.withTemporaryDirectory : (Error -> x) -> (Path -> Task x a) -> Task x a
Env.home : Maybe Path
Env.directories : String -> Maybe { config : Path, data : Path, state : Path, cache : Path }
File.watch : Path -> Stream Error Path          -- the path of each change

Net.addresses : String -> Task Error (List Address)  -- of a host's name

Console.size : () -> Maybe { columns : Int, rows : Int }  -- Nothing if it is no terminal
Console.readSecret : Task x (Maybe String)      -- a line that is not shown
```

- `File.sync` also puts the file's name on the disk, which is in its directory. Else a new file may be gone after a power cut.
- `File.removeAll` never follows a link, also if one is put in the place of a directory while it works, and refuses `/` and what ends in `.` or `..`.
  Its test never asks to remove anything outside of a directory of its own: what is refused is only shown to the function that looks at the text.
- `File.watch` watches a directory with all below it, also what is made later, or one file. inotify tells of single
  directories, so each is asked about; `node_modules` counts too, and the system has a limit on their number. If more changes than the
  system keeps, it gives the directory's own path.
- `Tcp.connect` tries all addresses of a name in turn. It knew only the first.
- What hides the typing is taken back however the program ends, but for SIGKILL.

## 7. Other sockets

Built.

```nuni
module Udp exposing (Socket, Packet, open)

type alias Packet =
    { address : Net.Address, port : Int, content : Bytes }

type alias Socket =
    { input : Stream Stream.Error Packet, output : Sink Stream.Error Packet }

open : { host : String, port : Int } -> (Net.Error -> x) -> (Socket -> Task x a) -> Task x a
```

```nuni
Tcp.configAt : Path -> Config
Tcp.connectAt : Path -> (Net.Error -> x) -> (Connection -> Task x a) -> Task x a
```

These are for sockets that are files (Unix sockets), as local databases have. A packet goes to an address, not to a name, which
would be looked up for each: `Net.addresses` gives those of a name, and `Net.addressFromString` reads one.

- Packets are received and sent up to 32 with one system call, so an echo keeps up with one in C that takes them singly
  ([numbers](perf-log.md)).
- `Tcp.listen` removes such a file at the end, and replaces one whose server was killed. It finds out by connecting to it, with the
  directory locked, so that of several servers that start at once one gets it.

## Then, in nuni

Built: [time, paths and other types](time.md); hex and base64 (`Bytes.toHex`, `fromHex`, `toBase64`, `toBase64Url`, `fromBase64`, in
`runtime/src/text.c`); `Url`, which gives what browsers do but refuses what they guess (`tests/url/compare.py` compares it with Node).

As packages of `nuni-lang`, beside [those for formats](parsers.md), which are there, and [`cli`](cli.md), which is too: [`parser`](parser-tool.md), `log`, `uuid`, `websocket`, `redis`, `postgres`,
`jwt`, `oauth`, `smtp`, `s3`.
