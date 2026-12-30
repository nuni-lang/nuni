# Cron

The package `nuni/cron`, agreed on with Codex and built on 2026-12-29: when something is due that is done again and again, written as `crontab` has it. It reads its text with [`parser`](parser.md).

```nuni
nightly : Cron
nightly =
    Cron.mustCompile "30 2 * * *"


main : Task String ()
main =
    do
        zone <- Zone.named "Europe/Berlin" |> Task.mapError Zone.errorToString
        Cron.stream zone nightly
            |> Stream.forEach (\due -> Console.print ("backup of " ++ Zone.toIso zone due))
```

## All of it

```nuni
type Cron                                        -- Eq by its text

mustCompile : String -> Cron                     -- for one in the program: a wrong one stops it
fromString : String -> Result Error Cron         -- for one that somebody typed
toString : Cron -> String

type Error
errorParts : Error -> { column : Int, reason : String }
errorToString : Error -> String

next : Zone -> Cron -> Instant -> Maybe Instant  -- the first one after a moment
stream : Zone -> Cron -> Stream x Instant        -- each when it is due, from now on
```

`mustCompile` is the name that `regex` has for the same. `next` gives `Nothing` only at the end of time, some 287,000 years from now. It is a plain function, so it can be tested without waiting, and `jobs` is to be built on it. `stream` is for a program that runs all the time.

## What it reads

Five parts: minute, hour, day of the month, month, day of the week.

| | |
|---|---|
| `*` | each |
| `5` `1-5` `1,15` `1-5,10` | one, from one to another, several |
| `*/15` `8-18/2` | each 15th from the first on, each second from 8 to 18 |
| `JAN` … `DEC`, `MON` … `SUN` | also small; `0` and `7` are both Sunday |
| `@hourly` `@daily` `@weekly` `@monthly` `@yearly` | as in `crontab` |

What is unclear, or is read in different ways by other programs, is an error that says what to write instead:

- six or seven parts (seconds first or years last), `?`, `L`, `W`, `#`, `@reboot`
- `5/15`, which some read as `5-59/15` and some not at all; `22-2`, which goes past the end; `*/90` for minutes, which would be each hour
- a day of the month together with a day of the week, as in `0 0 13 * 5`; one of the two has to be just `*`. `crontab` runs that on each 13th *and* on each Friday, and nearly everybody who writes it means Friday the 13th
- a step that is larger than its range, and anything beside a `*`: `*,5`
- a date that never comes, such as the 31st of February

The month always has to be right: `0 0 * 1 1` is each Monday in January. `5-7` includes Sunday, `FRI-SUN` is an error, as Sunday is 0. `*/35` is at :00 and :35 of each hour.

## When clocks are changed

In spring some times are not there, in autumn some are there twice. There are two kinds of schedules, and each does what one expects:

- **It is for all 24 hours: it is about how often.** It is due at each moment when the clock shows such a time. `*/15 * * * *` goes on each quarter of an hour, in both of the hours in autumn.
- **It is for certain hours: it is about times of the day.** Each time of each day counts once, and two at the same moment are one. One that is not there is due as much later as the clocks were put forward, so 02:30 is 03:30, and one that is there twice is due the first time. That is what `Zone.instant` does.

In UTC there is none of that: `Zone.utc`.

## How `stream` waits

- **What was missed is not made up for.** If a backup takes until after the next one was due, that one is left out, and it goes on with the next one. What is less than a minute late still comes, as no computer wakes to the microsecond. With `Stream.forEach` two never run at once.
- **It looks at the clock again at least once a minute**, so it is right again soon after the computer slept or its clock was set. If the clock is set back, a moment that has been does not come again. So if it was far ahead by mistake, nothing comes until that time.
- Two servers with the same program both run it. That one of them does it is for `jobs`, with the database.

## How `next` finds it

It goes through the minutes of the calendar that the schedule has, asks `Zone.find` when each is, and keeps the earliest one after the given moment. As the order can change where clocks do, it begins 28 hours before and stops only where nothing later can be earlier. Compared with a slow
program in Python that lists all minutes: 4,800 schedules in 14 zones, most of them around a change of clocks, without a difference.

That takes 2 µs for a time of the day, 11 µs for the 29th of February and 1.4 ms for `* * * * *`, which has the most minutes to look at. If `jobs` needs that faster, `Zone` can say when clocks change next.

## Left out until a program needs it

Seconds, for which there is `Stream.every`; the last day of a month; the one before a moment; a text such as "each day at 02:30"; making one of values and not of text.
