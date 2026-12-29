# UUIDs

Built on 2026-12-29 as the package `nuni/uuid`, in a repository of its own.

A UUID is a number of 128 bits that a program can make by itself, without asking a database, and that another program makes too only by a chance so small that none has to think of it. It is written as
`01a2c34a-a399-7b80-b418-f4da43760a17`.

```nuni
type alias Order =
    { id : Uuid, item : String }


order : String -> Order
order item =
    { id = Uuid.ordered (), item = item }
```

As JSON, and what is said of one that is wrong:

```
{"id":"01a2c34a-a399-7b80-b418-f4da43760a17","item":"tea"}
id: expected a UUID, as 0190c6a4-7e1b-7c3f-9a52-3d1f0e8b6c47
```

## All of it

```nuni
type Uuid                                -- Eq, Ord, Encode, Decode

random : () -> Uuid                      -- version 4: nothing but chance
ordered : () -> Uuid                     -- version 7: begins with the time, so later ones are nearly always greater

toString : Uuid -> String                -- small letters
fromString : String -> Maybe Uuid        -- also large letters
toBytes : Uuid -> Bytes                  -- the 16 bytes
fromBytes : Bytes -> Maybe Uuid
```

## Why so

- **Two ways to make one, by what they are for and not by their number.** `ordered` is for keys in a database: new rows go to the end of the index and not all over it. `random` is
  for what must not tell when it was made.
- **A type of its own**, so that an order's number is not taken for any text. With `Encode` and `Decode` it goes into JSON and into a `uuid` column of
  PostgreSQL as it is, and comes back as one, also in arrays and as a `Maybe`. This was tried with PostgreSQL 19.
- **They are calls and no `Task`**, as `Random.int` and `Instant.now ()` are.
- **`ordered` is exact to the microsecond.** Two made in the same microsecond are in any order, and so are those of computers whose clocks differ. A counter would mend the first,
  but every core would have to wait for it.
- **`fromString` takes only the usual form**, without braces, `urn:uuid:` or missing hyphens. It takes any version, as other programs make other ones.
- **Neither is a secret.** `random` is hard to guess, but what opens a door is better made with `Random.bytes 32`.

## Left out until a program needs it

Versions 1, 3, 5, 6 and 8; the time in an `ordered` one; the version of one that is there; the empty and the full one.

## What one costs

A million, one after another on one core, the best of three, on 2026-12-29:

| | `random` and `toString` | `ordered` and `toString` | `random`, `toString` and `fromString` |
| --- | --- | --- | --- |
| nuni | 0.24 s | 0.32 s | 0.47 s |
| Rust, `uuid` | 0.06 s | 0.10 s | 0.06 s |

That is a quarter of a microsecond for one, where a row in a database takes some hundred, so the code was left simple.
