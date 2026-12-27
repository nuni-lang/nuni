# PostgreSQL

A proposal of 2026-12-27, not built. It is for the package `postgres`: in nuni alone, on `Tcp`, `Tls` and `Crypto`, without C. What is said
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
- **Sharing connections costs something.** Requests/s of a server that looks up one row for each, 64 clients, one run of 3 s each,
  PostgreSQL held to 4 cores:

  | Cores | Connections | All who wait are woken | Only the first in the line |
  | --- | --- | --- | --- |
  | 1 | 10 | 39,800 | 36,900 |
  | 4 | 10 | 66,500 | 63,500 |
  | 12 | 4 | 27,600 | 34,300 |
  | 12 | 10 | 49,100 | 60,000 |
  | 12 | 64 | 111,500 | 106,600 |

  `pgbench`, which has no server around it, makes 140,000 with 10 connections. The line is proposed for fairness and for many cores; where few wait it
  is no faster. Ten connections do not get faster with more than about 4 cores. Connections of each core's own might, but a program cannot tell on which
  core it is. That can wait until a program is held up by it.
- **A finding in nuni:** `Task.bracket` cannot be interrupted while it gets something, and its documentation shows it waiting for a free seat. A
  program that waits so ignores SIGTERM. The package waits inside instead; the example should be changed.

Not tried: TLS, streams, transactions, cancelling on the server, `bytea`, arrays with quotes in them, a server that is restarted, ARM.

## What nuni itself needs

1. `Encode` and `Decode` for `Bytes`, as base64 in JSON, which is the custom. Without them there is no `bytea`.
2. A way for a package to read JSON inside its own `Reader`. The throwaway version writes each part of a `jsonb` out again to read it, which is
   right but slow.

Neither needs C. A certificate authority of one's own is `SSL_CERT_FILE` for now, which counts for the whole program.

## Left out for now

`listen` and `notify`; `copy`; several statements in one round trip; intervals, ranges and composite types, but as `String`; several hosts;
channel binding (`SCRAM-SHA-256-PLUS`), which needs the certificate from `Tls`. PgBouncer that shares connections by transaction has to be 1.21 or newer,
for prepared statements.

## How it would be built

1. The two additions to nuni, and the example of `Task.bracket`.
2. Login, statements, values and rows, with tests that need no server: names in SQL, arrays, messages cut at each byte, and the example of SCRAM in
   RFC 7677.
3. Connections, cancelling and TLS, then transactions, streams and `migrate`, against a real server. In CI that is PostgreSQL in a container, the
   oldest version supported and the newest; on this computer they run if `POSTGRES_TEST_URL` is set, and say so if they do not.
4. `links` on PostgreSQL as a trial, and what was awkward in [friction](friction.md).

## To decide

1. **Records for values and rows**, and `Sqlite` to follow? I recommend both.
2. **`:name` and not PostgreSQL's `$1`?** I recommend it: two values that are swapped are then no longer a mistake that nobody sees. The price is that SQL
   copied from elsewhere has to be changed.
3. **TLS unless told otherwise?** I recommend it, though a first try with Docker then needs `?sslmode=disable`.
4. **`Bytes` as base64 in JSON?** It holds for all JSON, not only here.
