# PostgreSQL

Proposed and built on 2026-12-27, not published yet. It is the package `postgres`, in a repository of its own: in nuni alone, on `Tcp`, `Tls` and `Crypto`, without C. What is said
to be tried was tried with a throwaway version against PostgreSQL 19. The examples are type-checked.

```nuni
type alias Link =
    { code : String, url : String, note : Maybe String, visits : Int, createdAt : Instant }


main : Task String ()
main =
    do
        config <-
            Env.get "DATABASE_URL"
                |> Result.fromMaybe "DATABASE_URL is not set"
                |> Result.andThen Postgres.config
                |> Task.fromResult
        Postgres.withDatabase config Postgres.errorToString <|
            \database ->
                do
                    Postgres.migrate migrations database |> Task.mapError Postgres.errorToString
                    Http.serve { host = "127.0.0.1", port = 8000, limit = 1000 } (respond database)
                        |> Task.mapError Net.errorToString


migrations : List String
migrations =
    [ """
      create table links (
          id bigint generated always as identity primary key,
          owner bigint not null,
          code text not null constraint code_taken unique,
          url text not null,
          note text,
          visits bigint not null default 0,
          created_at timestamptz not null default now()
      )
      """
    ]


list : Int -> Database -> Task Postgres.Error (List Link)
list owner =
    Postgres.query
        "select code, url, note, visits, created_at from links where owner = :owner order by id desc limit 100"
        { owner = owner }


visit : String -> Database -> Task Postgres.Error (Maybe String)
visit code =
    Postgres.first "update links set visits = visits + 1 where code = :code returning url" { code = code }


remove : Int -> String -> Database -> Task Postgres.Error Bool
remove owner code database =
    Postgres.execute "delete from links where owner = :owner and code = :code" { owner = owner, code = code } database
        |> Task.map (\count -> count > 0)
```

## The module

There is one, `Postgres`. Its functions are those of `Sqlite`, in the same order, so who knows one knows the other.

```nuni
config : String -> Result String Config                       -- "postgres://app:secret@db.example.com/shop"
withConnections : Int -> Config -> Config                      -- 10 without
withDatabase : Config -> (Error -> x) -> (Database -> Task x a) -> Task x a

query : (Encode p, Decode a) => String -> p -> Database -> Task Error (List a)
stream : (Encode p, Decode a) => String -> p -> Database -> Stream Error a
first : (Encode p, Decode a) => String -> p -> Database -> Task Error (Maybe a)
execute : Encode p => String -> p -> Database -> Task Error Int

transaction : (Error -> x) -> (Database -> Task x a) -> Database -> Task x a
migrate : List String -> Database -> Task Error ()

errorToString : Error -> String
```

## Values and rows are records

This is the one large difference from `Sqlite`, which takes `[ ( "owner", Encode.int owner ) ]` and a decoder. Here the values are a
record, whose fields are the `:names` in the SQL, and the row is whatever type the function says it gives. `Csv.records` finds its columns the
same way.

- **A row** is a record, by the names of its columns; a tuple, by position; or a single value, for one column. `createdAt` is also the column
  `created_at`, and `:created_at` the field `createdAt`. Columns without a field are skipped.
- **A column that is not there is an error, also for a `Maybe`.** Elsewhere a missing field is `Nothing`. Here it would turn a mistyped name into
  a table that seems to be empty.
- **Values are never part of the text**, so nothing in them can change what a statement does. A `:name` without a field, or a field without a
  `:name`, is an error before anything is sent.
- **No values** are `{}`.
- `:name` in a string, a comment or a quoted name is left alone, and so is `::int`. In a slice of an array write `a[1: n]`, with a space.

| PostgreSQL | nuni |
| --- | --- |
| `smallint`, `integer`, `bigint` | `Int` |
| `real`, `double precision` | `Float` |
| `numeric` | `Int` if it is whole and fits, as in `sum(visits)`; `Float`, rounded; `String` with every digit |
| `text`, `varchar`, `uuid`, and all that is not named here | `String`, as PostgreSQL writes it |
| `boolean` | `Bool` |
| `timestamptz`, `date`, `time` | `Instant`, `Date`, `Time` |
| `timestamp` | `String`. Not `Instant`: without a zone it is no moment |
| an enum | a type without values that derives `Encode` and `Decode`: `Draft` is `'Draft'` |
| `json`, `jsonb` | any type with `Encode` and `Decode` |
| an array | `List` |
| `bytea` | `Bytes`, once they have `Encode` and `Decode` ([below](#what-nuni-itself-needs)) |
| `null` | `Nothing` |

A type of your own, such as a `Url` that is checked, works through `Codec.check` and `Codec.via`, as in JSON.

Many rows go in with one statement, since a list of records is JSON where the statement asks for that:

```nuni
type alias Hit =
    { page : String, at : Instant }


record : List Hit -> Database -> Task Postgres.Error Int
record hits =
    Postgres.execute
        """
        insert into hits (page, at)
        select page, at from jsonb_to_recordset(:hits) as hit(page text, at timestamptz)
        """
        { hits = hits }
```

**Against it:** the type of the row has to be known from an annotation, and SQL and type are compared when the statement runs, not when the
program is compiled. The second is so with decoders too. What a decoder can do and a type cannot, such as choosing by a column, is
`Task.map` or `Result` afterwards.

**The other way** is the shape `Sqlite` has: a decoder for each kind of row, and each column named three times, in the type, the decoder and the SQL. I would
rather change `Sqlite` to this one afterwards, as a step of its own.

## Large results

```nuni
export : Database -> Path -> Task String ()
export database path =
    everything database
        |> Stream.mapError Postgres.errorToString
        |> Csv.write ',' [ ( "Code", .code ), ( "Visits", .visits >> String.fromInt ) ]
        |> Stream.into (Sink.mapError File.errorToString (File.sink path))


everything : Database -> Stream Postgres.Error Link
everything =
    Postgres.stream "select code, url, note, visits, created_at from links order by id" {}
```

The server is asked for a few hundred rows at a time, so a slow reader slows it down and memory does not grow. An open stream has a connection to
itself; in a transaction it shares the transaction's, and other statements may run between its rows. `query` keeps all rows.

## Transactions

```nuni
move : { from : Int, to : Int, amount : Int } -> Database -> Task Postgres.Error ()
move { from, to, amount } =
    Postgres.transaction identity
        (\database ->
            do
                _ <- Postgres.execute "update accounts set balance = balance - :amount where id = :id" { amount = amount, id = from } database
                _ <- Postgres.execute "update accounts set balance = balance + :amount where id = :id" { amount = amount, id = to } database
                Task.succeed ()
        )
```

All of it happens or nothing: a failure or a cancelled task undoes it. One in another is a savepoint. Two things differ from SQLite:

- **After a statement has failed, PostgreSQL refuses all others in that transaction.** So what may fail and be tried again goes into a transaction
  of its own inside:

  ```nuni
  create : Int -> String -> Database -> Task Postgres.Error String
  create owner url outer =
      let
          code =
              Bytes.toHex (Random.bytes 4)
      in
      Postgres.transaction identity
          (Postgres.execute "insert into links (owner, code, url) values (:owner, :code, :url)" { owner = owner, code = code, url = url })
          outer
          |> Task.map (\_ -> code)
          |> Task.onError
              (\error ->
                  case error of
                      Postgres.Conflict { constraint } ->
                          if constraint == "code_taken" then
                              create owner url outer

                          else
                              Task.fail error

                      _ ->
                          Task.fail error
              )
  ```

- **`commit` can end in a rollback without an error**, if a failure before it was swallowed. The package looks at what the server
  answers and makes it one.

Another level of isolation is a first statement in it: `set transaction isolation level serializable`.

`migrate` is that of `Sqlite`: a list of all that was ever done to the tables, of which a database gets what it has not had, all or nothing. How many it
had is in the table `nuni_migrations`. A lock lets several servers start at once. What cannot run in a transaction, as `create index
concurrently`, is not for it.

## Errors

```nuni
type Error
    = Conflict { constraint : String, reason : String }  -- a rule of the tables, by its name
    | Mismatch String                                    -- the row is not what the type says: "visits: expected …"
    | Refused { sql : String, reason : String }          -- a mistake in the statement or its values
    | Repeat String                                      -- two transactions got in each other's way: the same one may work now
    | Busy                                               -- no connection became free within 5 seconds
    | NotConnected String                                -- no server, a wrong password, a certificate: nothing was done
    | Lost String                                        -- the connection ended before the answer
    | Failed { code : String, reason : String }          -- all else, with PostgreSQL's code
```

After `Lost` nobody knows whether the statement took effect, so nothing is sent again by itself. `Busy` is what a server
answers with 503. No text of an error has the password in it.

## Connections

- **`withDatabase` opens one at once**, so a wrong password is found when the program starts, and more as they are needed. All are closed at its end.
- **All cores share them.** A statement borrows one, and a transaction or a stream keeps it until its end. In a transaction, a statement on
  the outer `Database` needs a second one, as in `Sqlite`: use the inner.
- **Who waits stands in a line**, and leaves it when cancelled.
- **A statement that is cancelled**, as by `Task.timeout`, is stopped on the server too. Its connection is closed and another takes its place.
- **Each statement is prepared once** for a connection, which keeps the last 256, and then costs one round trip.
- **One that was idle for 5 seconds is asked first** whether it still lives, so a server that was restarted is no error to the next request.
- **TLS is the default**, with the certificate checked, but for `localhost`, `127.0.0.1`, `::1` and sockets that are files. Over a network
  of one's own, as in Docker, write `?sslmode=disable`; without it the error says so. `require` checks the certificate too, which other drivers do
  not. `prefer` and `allow` are refused, as they are silent when somebody in between takes the encryption away.
- **Passwords** go by SCRAM-SHA-256, the default since PostgreSQL 14. MD5 is refused; PostgreSQL itself is giving it up.
- `postgres:///shop?host=/run/postgresql` is a socket.

## What was tried

The throwaway version has about 1,300 lines and is not kept. It logs in with SCRAM, prepares, sends records and reads them.

- Records, tuples, `Maybe`, dates, enums, `jsonb` and simple arrays went both ways, and a mistyped column was an error.
- **Reading is fast enough as text.** A million rows of four columns took 0.34 s from the question to a list of records; `psql` takes 0.45 s to
  print them to `/dev/null`. So numbers need not go in PostgreSQL's binary form. That could change later without a change of the API.
- **Sharing connections costs something.** Requests/s of a server that looks up one row for each, 60 clients, medians of three runs of 1.5 s,
  PostgreSQL on 8 cores of the same computer. The runs differ by up to a third, so only large differences count:

  | Cores | Connections | All who wait are woken | Only the first in the line |
  | --- | --- | --- | --- |
  | 1 | 10 | 37,800 | 37,100 |
  | 4 | 10 | 90,800 | 61,600 |
  | 10 | 10 | 66,700 | 77,800 |
  | 12 | 4 | 35,300 | 44,800 |
  | 12 | 64 | 132,700 | 133,400 |

  `pgbench`, which has no server around it, makes 208,000 with 10 connections. The line is proposed because it is fair and better with many cores, but
  at 4 cores it is a third slower.
- **It can be made faster later** without a change of the API, as a `Database` does not show its connections. Ten servers of one core and one
  connection each, which is what connections of each core's own would be like, made 96,300 together, against 77,800 for one that shares. For that the
  package has to know on which core it is, which nuni would have to tell it. Not tried: to give a connection to somebody on the same core first, and to send
  several statements over one connection without waiting for the answers. Until then more connections help most.
- **A finding in nuni:** `Task.bracket` cannot be interrupted while it gets something, and its documentation shows it waiting for a free seat. A
  program that waits so ignores SIGTERM. The package waits inside instead; the example should be changed.

## What nuni itself needs

1. `Encode` and `Decode` for `Bytes`, as base64 in JSON, which is the custom. Without them there is no `bytea`.
2. A way for a package to read JSON inside its own `Reader`. The throwaway version writes each part of a `jsonb` out again to read it, which is
   right but slow.

Neither needs C. A certificate authority of one's own is `SSL_CERT_FILE` for now, which counts for the whole program.

## Left out for now

`copy`; several statements in one round trip; intervals, ranges and composite types, but as `String`; several hosts;
channel binding (`SCRAM-SHA-256-PLUS`), which needs the certificate from `Tls`. PgBouncer that shares connections by transaction has to be 1.21 or newer,
for prepared statements.

## Built

As proposed. 62 tests need no server; 50 more passed with PostgreSQL 19, and with 17 in TLS (all but those of `watch` also with 15). Not tried: ARM, PgBouncer. The connections are in one
module that nothing else looks into, `Postgres.Pool`.

### Notifications

Added after the proposal, and also approved:

```nuni
listen : String -> Database -> Stream Error String
```

All who listen share one connection beside the others, opened for the first of them and closed 30 s after the last; 400 clients of a server on 8 cores were tried. It
is asked for a sign of life every 30 s, as it may break without a word: a paused server was noticed after 35 s. The streams then fail with `Lost`, and nothing is
connected again behind the program's back, since notifications may be missing. One that lets 4 MB pile up fails too, and the others go on.

A program that shows a state and follows its changes has to listen first and read the state then, or it misses what comes in between. `watch` does that:

```nuni
watch : String -> (Database -> Task Error a) -> Database -> Stream Error a
```

It reads for the first time when the server has said that it tells of the channel, and again after notifications: once for all that came meanwhile.

### Against Go and Rust

One server that answers with one row by its id, 60 clients, all on one computer, medians of three runs of 1.2 s. Go 1.27.5 with `pgx` 5.14.1 and `net/http`; Rust
1.100 with `tokio-postgres` 0.7.19, `deadpool-postgres` and `axum`. In brackets the processor time of the server for one request.

| Cores | Connections | nuni | Go | Rust |
| --- | --- | --- | --- | --- |
| 1 | 10 | 36,700/s (22 µs) | 35,300/s (23 µs) | 56,500/s (13 µs) |
| 4 | 10 | 70,500/s (43 µs) | 91,400/s (34 µs) | 138,300/s (19 µs) |
| 10 | 10 | 73,700/s (67 µs) | 110,000/s (52 µs) | 140,600/s (31 µs) |
| 12 | 64 | 171,400/s (47 µs) | 172,400/s (47 µs) | 191,400/s (29 µs) |
| 1, no database | | 130,600/s (5.4 µs) | 79,300/s (10 µs) | 131,200/s (5.3 µs) |
| 10, no database | | 735,600/s (8.5 µs) | 382,200/s (20 µs) | 529,900/s (11 µs) |

A million rows into a list, medians of five: nuni 0.44 s (0.39 s of processor, 107 MB), Go 0.33 s (0.38 s, 166 MB), Rust 0.37 s (0.30 s, 125 MB).

- **What is slow is the package, not the server.** Without a database nuni is as fast as Rust on one core, and faster on ten.
- **Few connections on many cores** was the worst, and is better since. Each core that had used a connection once was told by the system of everything that came
  on it from then on: with 10 of each, 86 % of what woke a core was not for it, and nuni's threads went to sleep 4.1 times for a request (Go's 0.6, Rust's 0.8). Now a
  core asks only while it waits (`nuni_watch` in `runtime/src/host.c`), and they sleep 1.1 times. Measured again, all in one go, medians of three:

  | Cores | Connections | nuni before | nuni now | Go | Rust |
  | --- | --- | --- | --- | --- | --- |
  | 1 | 10 | 35,300/s (22 µs) | 35,400/s (22 µs) | 32,500/s (25 µs) | 51,500/s (14 µs) |
  | 4 | 10 | 56,100/s (47 µs) | 70,500/s (37 µs) | 88,700/s (35 µs) | 133,100/s (21 µs) |
  | 10 | 10 | 72,400/s (67 µs) | 83,500/s (50 µs) | 105,600/s (54 µs) | 135,000/s (31 µs) |
  | 12 | 64 | 164,100/s (48 µs) | 169,500/s (44 µs) | 163,600/s (48 µs) | 181,000/s (30 µs) |

  What is left there is probably the wait for a free connection. Several statements at once over one connection would be next.
- **On one core** a statement costs 16 µs, Go's 13 and Rust's 7. 41 % of nuni's time is in the program itself and 23 % of Rust's; no single function stands out.
- **Many rows:** nuni needs as much processor time as Go, but takes a third longer. Why was not looked into.
## The plan was

1. The two additions to nuni, and the example of `Task.bracket`.
2. Login, statements, values and rows, with tests that need no server: names in SQL, arrays, messages cut at each byte, and the example of SCRAM in
   RFC 7677.
3. Connections, cancelling and TLS, then transactions, streams and `migrate`, against a real server. In CI that is PostgreSQL in a container, the
   oldest version supported and the newest; on this computer they run if `POSTGRES_TEST_URL` is set, and say so if they do not.
4. `links` on PostgreSQL as a trial, and what was awkward in [friction](friction.md).

## Decided

1. **Records for values and rows.** `Sqlite` follows, as a step of its own.
2. **`:name`, and not PostgreSQL's `$1`:** two values that are swapped are then no mistake that nobody sees.
3. **TLS unless told otherwise.**
4. **`Bytes` are base64 in JSON,** everywhere.
5. **Sharing connections must be possible to improve later,** which is why nothing of it shows in the API.
