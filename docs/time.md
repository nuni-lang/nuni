# Time, and types that say what a value is

Built. Two parts: time that is right from the start, and the places in the library where a bare
`Int` or `String` can be mistaken for something else.

## The rule

A value gets a type of its own if a bare one can be **mistaken**: for another unit (`Task.sleep 5`), for its neighbour
(`checkPassword hash password`), or for something that was never checked (a port, a date). It stays bare if it is a count, an
index or text and nothing else, and if a record's field already says what it is.

Such a type costs nothing when the program runs: 500 million additions of an `Int` in a type of its own took 0.23 s, of a bare
one 0.22 to 0.24 s, in the same memory.

## Time

Each question has its type, and there is no way from one to another without saying what is missing.

| Type | What it is | Example |
| --- | --- | --- |
| `Duration` | how long | 1.5 seconds |
| `Instant` | a moment, the same everywhere | when a request came |
| `Date` | a day in a calendar, nowhere in particular | a birthday |
| `Time` | a time of day, nowhere in particular | 09:30 |
| `Zone` | what clocks show at a place, and when that changes | America/Argentina/Buenos_Aires |

All are whole microseconds or days inside, never a `Float`. A moment so reaches 290,000 years either way. Nanoseconds in 64 bits
would end in 2262.

```nuni
module Duration exposing (Duration, zero, microseconds, milliseconds, seconds, minutes, hours, add, subtract, times, Stopwatch, start, elapsed, ...)

seconds : Int -> Duration        -- and so for each unit
inSeconds : Duration -> Float    -- and so for each unit
inWholeSeconds : Duration -> Int -- the same, cut off
toString : Duration -> String    -- "1.5s", "2m 3s"

start : () -> Stopwatch          -- the clock that is never set, for measuring
elapsed : Stopwatch -> Duration
```

There is no `Duration.days`. A day has 23 or 25 hours twice a year, so days are added to a `Date`, and who means 24 hours writes
`Duration.hours 24`.

```nuni
module Instant exposing (Instant, now, add, subtract, since, toIso, fromIso, toUnix, fromUnix)

now : () -> Instant
add : Duration -> Instant -> Instant
since : Instant -> Instant -> Duration      -- since earlier later

toIso : Instant -> String             -- "2026-12-26T18:04:05.25Z" (RFC 3339)
fromIso : String -> Maybe Instant     -- needs `Z` or an offset: without one it is no moment

toUnix : Instant -> Duration          -- since the start of 1970; so nobody confuses seconds and milliseconds
fromUnix : Duration -> Instant
```

```nuni
module Date exposing (Date, Month(..), Weekday(..), from, year, month, day, weekday, addDays, addMonths, addYears, daysFrom, toUnixDays, fromUnixDays, toIso, fromIso)

from : Int -> Month -> Int -> Maybe Date   -- Nothing for 30 February
addMonths : Int -> Date -> Date            -- 31 January and a month is 28 or 29 February
daysFrom : Date -> Date -> Int
```

```nuni
module Time exposing (Time, from, midnight, hour, minute, second, microsecond, sinceMidnight, fromMidnight, toIso, fromIso)

from : Int -> Int -> Maybe Time       -- hour and minute
```

```nuni
module Zone exposing (Zone, Local, Found(..), utc, local, named, at, find, instant, offset, toIso)

type alias Local =
    { date : Date, time : Time }

local : Task x Zone                   -- this machine's
named : String -> Task Error Zone     -- "Europe/Berlin"

at : Zone -> Instant -> Local         -- always has an answer
find : Zone -> Local -> Found         -- may not:

type Found
    = Once Instant
    | Twice Instant Instant           -- clocks went back: it was 02:30 two times
    | Never Instant                   -- clocks went forward: there was no 02:30, but this moment is as long after the change

instant : Zone -> Local -> Instant    -- for who does not care: the first of two, or the one after the gap
```

"Every day at 09:00" is then right across the change of the clocks, as one goes through the calendar and not through 24 hours:

```nuni
tomorrow zone time =
    let
        today =
            Zone.at zone (Instant.now ())
    in
    Zone.instant zone { date = Date.addDays 1 today.date, time = time }
```

- **Zones come from the system** (`/usr/share/zoneinfo`, or `TZDIR`), which keeps them up to date. That makes them a `Task`. A
  bare container has none: `named` then fails and says so, and `utc` always works. A package may bring its own later. For dates after a
  file's table, the rule at its end counts.
- **`Encode` and `Decode`**: `Instant`, `Date` and `Time` are ISO texts in JSON. `Duration` has no instance, because JSON has no
  custom for it: a program says the unit.
- **Leap seconds** do not exist, as in the system's clock. `fromIso` takes `23:59:60` as the next second.
- **Not yet**: formats in the languages of people, weeks of the year, other calendars.
- **Tests**: `tests/time/compare.py` compares with Python: every day of the years from 1 to 9999, and for each of the 598 zones of the
  system each change from 1900 to 2100 with a second before and after, from a moment to clocks and back. 695,524 questions, no
  difference. `tests/host/Times.nuni` has the rest.

## The rest of the library

**Durations and moments**

| Before | Now |
| --- | --- |
| `Task.sleep : Float -> …`, `Task.timeout : Float -> …` | `Duration -> …` |
| `Stream.every : Float -> …`, `Stream.timeout : Float -> …` | `Duration -> …` |
| `Time.elapsed : () -> Float` | `Stopwatch -> Duration` |
| `modified : Time.Posix` in `File.Info` and `Archive.File` | `modified : Instant` |

**Passwords**: the two of `checkPassword` could be swapped, and the check then always failed.

```nuni
Crypto.hashPassword : Password -> Task x PasswordHash
Crypto.checkPassword : Password -> PasswordHash -> Task x Bool

Crypto.password : String -> Password
Crypto.passwordHashToString : PasswordHash -> String   -- to store it, and back:
Crypto.passwordHashFromString : String -> PasswordHash
```

`Debug.toString` shows neither. `Console.readSecret` gives a `String`, as not every secret is a password.

**Paths**: `File.write path text` and `File.rename from to` took two strings each.

```nuni
module Path exposing (Path, from, toString, join, parent, name, extension)

File.write : Path -> String -> Task Error ()
File.rename : { from : Path, to : Path } -> Task Error ()
File.watch : Path -> Stream Error Path

File.read (Path.from "notes.txt")
```

**Addresses**: `Net.addresses` gives them, and `Udp` needs them. A name in a packet was looked up for each one.

```nuni
Net.addresses : String -> Task Error (List Address)
Net.addressFromString : String -> Maybe Address     -- "::ffff:1.2.3.4" and "1.2.3.4" are the same
Net.addressToString : Address -> String
type alias Packet = { address : Address, port : Int, content : Bytes }
```

`Tcp.connect` still takes a `String`, which may be a name.

**Sizes**: limits in bytes, which were easy to get wrong by a factor of 1,000.

```nuni
Http.readJson (Size.megabytes 1) request
Compress.decompress Compress.gzip (Size.megabytes 100) bytes
```

So too `Http.readBytes`, `Http.readText`, `Stream.limit`, `Stream.linesUpTo`, `File.truncate`, and `size` in `File.Info` and `Archive.File`. Indexes into bytes and
`Bytes.width` stay `Int`: one counts with them.

**Smaller ones**

| Before | Now | Why |
| --- | --- | --- |
| `exitCode : Int`, 128 + n for a signal | `exit : Exit`, `Exited Int \| Killed Int` | a program can exit with 137 itself |
| `Http.serve … -> Task String ()` | `Task Net.Error ()` | as `Tcp.listen` |
| `Http.json : String -> Response` | `Encode a => a -> Response` | took any text, JSON or not |
| `method : String` in `Http.Request` | `Get \| Post \| … \| Other String` | `"get"` never matched |

**What stays bare, and why**

- **Ports**: always a field named `port` beside a host. The one mistake left is a number that is none, and that is reported.
- **SQL**: a type around it would be put on by hand each time and stop nobody from gluing text together. Parameters are what helps, and
  there are.
- **HTTP statuses**: `Http.status 404` is what everybody knows them by.
- **Counts**: `Stream.take`, `Channel.new`, `withLimit`.

## In which order

1. `Duration`, `Instant` and what uses them, `Password`.
2. `Date`, `Time`, `Zone`.
3. `Path`, `Size`, `Address` and the smaller ones.

Each step changes the programs, tests and documentation that use it. There are no old names left beside the new.
