module Stream exposing
    ( Stream, fold, forEach, foldTask, into, toList, first, collect
    , empty, fromList, fromTask, poll, unfold, every, bracket
    , map, filter, filterMap, take, takeWhile, drop, scan, groupsOf
    , append, concatMap, zip
    , lines, linesUpTo, text, limit
    , mapTask, buffer, merge, timeout
    , mapError, onError
    , Error(..), errorToString
    )

{-| Values that come one after the other: the bytes of a file or a connection, lines, rows, events.

    total : Task File.Error Int
    total =
        File.stream "sales.csv"
            |> Stream.lines
            |> Stream.filterMap amount
            |> Stream.fold (+) 0

A stream is a description, as a task is. Nothing happens until something runs it, such as `fold` or `into`. What it
needs, say a file, is opened then, and closed when it ends, fails, is cancelled or nobody wants more of it. One that is
run twice does its work twice.

Nothing is read before it is asked for, so a stream of any length takes little memory, and one who is slow to take
values slows down where they come from. Values travel in groups, as many as there are: a read of a file gives all lines
in it at once. A group never waits to become larger.

@docs Stream


# Running

@docs fold, forEach, foldTask, into, toList, first, collect


# Making

@docs empty, fromList, fromTask, poll, unfold, every, bracket


# Changing

@docs map, filter, filterMap, take, takeWhile, drop, scan, groupsOf


# Several

@docs append, concatMap, zip


# Bytes and text

@docs lines, linesUpTo, text, limit


# At the same time

@docs mapTask, buffer, merge, timeout


# Errors

@docs mapError, onError, Error, errorToString

-}

import Basics exposing (..)
import Bytes
import Host exposing (Bytes, Sink(..), Step(..), Stream(..), Task)
import List exposing ((::))
import Maybe exposing (Maybe(..))
import Result exposing (Result(..))
import String exposing (String)
import Task
import Tuple


{-| Some values `a`, each when it is there, and then the end or a failure `x`.
-}
type alias Stream x a =
    Host.Stream x a


{-| Why bytes did not come or go.
-}
type Error
    = Closed
    | TimedOut
    | Failed String


{-| Say what went wrong.
-}
errorToString : Error -> String
errorToString error =
    case error of
        Closed ->
            "the stream is closed"

        TimedOut ->
            "nothing came in time"

        Failed why ->
            why



-- STEPS


{-| Changes each group of values.
-}
groups : (List a -> List b) -> Stream x a -> Stream x b
groups f stream =
    case stream of
        Known list ->
            Known (f list)

        Plain from ->
            Plain (groupsFrom f from)

        Stream start ->
            Stream (\scope -> groupsFrom f (start scope))


groupsFrom : (List a -> List b) -> Task x (Step x a) -> Task x (Step x b)
groupsFrom f from =
    from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        Task.succeed End

                    More list next ->
                        case f list of
                            [] ->
                                groupsFrom f next

                            some ->
                                Task.succeed (More some (groupsFrom f next))

                    Bulk { pieces } ->
                        groupsFrom f pieces
            )


{-| Goes through the groups with a state, which can end the stream early (`Nothing`). At the end, `last` may add some.
-}
walk : (List a -> s -> ( List b, Maybe s )) -> (s -> List b) -> s -> Stream x a -> Stream x b
walk f last state stream =
    Stream
        (\scope ->
            let
                -- Of its own, to be closed before the whole stream ends.
                part =
                    Host.scope scope
            in
            walkFrom part f last state (Host.open stream part)
        )


walkFrom : Int -> (List a -> s -> ( List b, Maybe s )) -> (s -> List b) -> s -> Task x (Step x a) -> Task x (Step x b)
walkFrom part f last state from =
    from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        Task.succeed (Host.known (last state))

                    More list next ->
                        case f list state of
                            ( some, Just newer ) ->
                                case some of
                                    [] ->
                                        walkFrom part f last newer next

                                    _ ->
                                        Task.succeed (More some (walkFrom part f last newer next))

                            ( some, Nothing ) ->
                                Task.map (\_ -> Host.known some) (Host.shut part)

                    Bulk { pieces } ->
                        walkFrom part f last state pieces
            )



-- RUNNING


{-| Bring all values together, from the first to the last.

    Stream.fold (\line count -> count + 1) 0 (Stream.lines Console.stdin)

-}
fold : (a -> b -> b) -> b -> Stream x a -> Task x b
fold f start stream =
    case stream of
        Known list ->
            Task.succeed (List.foldl f start list)

        _ ->
            Host.running stream (foldFrom f start)


foldFrom : (a -> b -> b) -> b -> Task x (Step x a) -> Task x b
foldFrom f state from =
    from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        Task.succeed state

                    More list next ->
                        foldFrom f (List.foldl f state list) next

                    Bulk { pieces } ->
                        foldFrom f state pieces
            )


{-| The same with a task for each value.
-}
foldTask : (a -> b -> Task x b) -> b -> Stream x a -> Task x b
foldTask f start stream =
    Host.running stream (foldTaskFrom f start)


foldTaskFrom : (a -> b -> Task x b) -> b -> Task x (Step x a) -> Task x b
foldTaskFrom f state from =
    from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        Task.succeed state

                    More list next ->
                        foldTaskList f state list
                            |> Task.andThen (\newer -> foldTaskFrom f newer next)

                    Bulk { pieces } ->
                        foldTaskFrom f state pieces
            )


foldTaskList : (a -> b -> Task x b) -> b -> List a -> Task x b
foldTaskList f state list =
    case list of
        [] ->
            Task.succeed state

        a :: rest ->
            Task.andThen (\newer -> foldTaskList f newer rest) (f a state)


{-| Run a task for each value, one after the other. To run several at once there is `mapTask`.
-}
forEach : (a -> Task x ()) -> Stream x a -> Task x ()
forEach f stream =
    foldTask (\a _ -> f a) () stream


{-| Give all values to a sink.

    download : Tcp.Connection -> Task String ()
    download connection =
        File.stream "video.mp4"
            |> Stream.mapError File.errorToString
            |> Stream.into (Sink.mapError Stream.errorToString connection.output)

From a file or a connection to another, the bytes do not pass through the program if the system can move them itself.

-}
into : Sink x a -> Stream x a -> Task x ()
into (Sink start) stream =
    Host.scoped
        (\scope ->
            start scope
                |> Task.andThen
                    (\drain ->
                        intoFrom drain (Host.open stream scope)
                            |> Task.andThen (\_ -> drain.end)
                    )
        )


intoFrom : Host.Drain x a -> Task x (Step x a) -> Task x ()
intoFrom drain from =
    from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        Task.succeed ()

                    More list next ->
                        drain.put list |> Task.andThen (\_ -> intoFrom drain next)

                    Bulk bulk ->
                        if drain.to < 0 || bulk.from < 0 then
                            intoFrom drain bulk.pieces

                        else
                            Host.Task (\ok err -> Host.transfer bulk.from drain.to bulk.most (\n _ -> moved drain bulk n ok err))
            )


moved : Host.Drain x a -> Host.Moving x a -> Int -> (() -> Int) -> (x -> Int) -> Int
moved drain bulk n ok err =
    if n >= 0 then
        ok ()

    else if n == -38 then
        let
            (Host.Task run) =
                intoFrom drain bulk.pieces
        in
        run ok err

    else if n < -1000 then
        err (drain.failure (-1000 - n))

    else
        case bulk.failure (negate n) of
            Just x ->
                err x

            Nothing ->
                ok ()


{-| All values. The list takes the memory that a stream does not.
-}
toList : Stream x a -> Task x (List a)
toList stream =
    case stream of
        Known list ->
            Task.succeed list

        _ ->
            fold (\a list -> List.push a list) [] stream


{-| The first value, if there is any. The stream is closed then.
-}
first : Stream x a -> Task x (Maybe a)
first stream =
    Task.map List.head (toList (take 1 stream))


{-| All bytes together.
-}
collect : Stream x Bytes -> Task x Bytes
collect stream =
    case stream of
        Known pieces ->
            Task.succeed (joined pieces)

        _ ->
            Host.running stream
                (Task.andThen
                    (\step ->
                        case step of
                            Bulk { whole, pieces } ->
                                case whole of
                                    Just all ->
                                        Task.map joined all

                                    Nothing ->
                                        collectFrom pieces

                            _ ->
                                collectFrom (Task.succeed step)
                    )
                )


collectFrom : Task x (Step x Bytes) -> Task x Bytes
collectFrom from =
    foldFrom (\piece before -> Bytes.append before piece) Bytes.empty from



-- MAKING


{-| No values.
-}
empty : Stream x a
empty =
    Known []


{-| -}
fromList : List a -> Stream x a
fromList list =
    Known list


{-| The one value a task gives.
-}
fromTask : Task x a -> Stream x a
fromTask task =
    Plain (Task.map (\a -> Host.known [ a ]) task)


{-| What a task gives each time it is run, until it gives `Nothing`.
-}
poll : Task x (Maybe a) -> Stream x a
poll task =
    unfold (\_ -> Task.map (Maybe.map (\a -> ( a, () ))) task) ()


{-| Make a stream from a state: each time the next value and state, or `Nothing` at the end.

    pages : Stream Error Page
    pages =
        Stream.unfold
            (\next ->
                case next of
                    Nothing ->
                        Task.succeed Nothing

                    Just url ->
                        fetchPage url |> Task.map (\page -> Just ( page, page.next ))
            )
            (Just firstUrl)

-}
unfold : (s -> Task x (Maybe ( a, s ))) -> s -> Stream x a
unfold f state =
    Plain (Task.defer (\_ -> unfoldFrom f state))


unfoldFrom : (s -> Task x (Maybe ( a, s ))) -> s -> Task x (Step x a)
unfoldFrom f state =
    f state
        |> Task.map
            (\got ->
                case got of
                    Just ( a, newer ) ->
                        More [ a ] (Task.defer (\_ -> unfoldFrom f newer))

                    Nothing ->
                        End
            )


{-| 1, 2, 3 and so on, one after each wait of so many milliseconds. It has no end.
-}
every : Float -> Stream x Int
every ms =
    unfold (\n -> Task.map (\_ -> Just ( n, n + 1 )) (Task.sleep ms)) 1


{-| Get something, make a stream with it, and give it back when that is closed, whatever happens.
-}
bracket : Task x r -> (r -> Task Never ()) -> (r -> Stream x a) -> Stream x a
bracket get giveBack use =
    Stream (\scope -> Task.andThen (\r -> Host.open (use r) scope) (Host.acquire scope get giveBack))



-- CHANGING


{-| -}
map : (a -> b) -> Stream x a -> Stream x b
map f stream =
    groups (List.map f) stream


{-| -}
filter : (a -> Bool) -> Stream x a -> Stream x a
filter keep stream =
    groups (List.filter keep) stream


{-| -}
filterMap : (a -> Maybe b) -> Stream x a -> Stream x b
filterMap f stream =
    groups (List.filterMap f) stream


{-| At most the first `n` values. The stream is closed once they have come.
-}
take : Int -> Stream x a -> Stream x a
take n stream =
    if n <= 0 then
        empty

    else
        walk
            (\list left ->
                let
                    count =
                        List.length list
                in
                if count < left then
                    ( list, Just (left - count) )

                else
                    ( List.take left list, Nothing )
            )
            (\_ -> [])
            n
            stream


{-| The values before the first that does not pass.
-}
takeWhile : (a -> Bool) -> Stream x a -> Stream x a
takeWhile keep stream =
    walk
        (\list _ ->
            case until keep list 0 of
                Just n ->
                    ( List.take n list, Nothing )

                Nothing ->
                    ( list, Just () )
        )
        (\_ -> [])
        ()
        stream


{-| Where the first value is that does not pass.
-}
until : (a -> Bool) -> List a -> Int -> Maybe Int
until keep list i =
    case list of
        [] ->
            Nothing

        a :: rest ->
            if keep a then
                until keep rest (i + 1)

            else
                Just i


{-| All but the first `n` values.
-}
drop : Int -> Stream x a -> Stream x a
drop n stream =
    walk
        (\list left ->
            if left <= 0 then
                ( list, Just 0 )

            else
                ( List.drop left list, Just (left - List.length list) )
        )
        (\_ -> [])
        n
        stream


{-| Go through the values with a state, giving any number of values for each, and some more at the end: a small
machine, for parsers and protocols.

    -- Joins lines that end with a backslash.
    joined : Stream x String -> Stream x String
    joined =
        Stream.scan
            (\line before ->
                if String.endsWith "\\" line then
                    ( before ++ String.dropRight 1 line, [] )

                else
                    ( "", [ before ++ line ] )
            )
            (\before ->
                if before == "" then
                    []

                else
                    [ before ]
            )
            ""

-}
scan : (a -> s -> ( s, List b )) -> (s -> List b) -> s -> Stream x a -> Stream x b
scan f last state stream =
    walk
        (\list before ->
            let
                ( newer, some ) =
                    scanList f list before []
            in
            ( some, Just newer )
        )
        last
        state
        stream


scanList : (a -> s -> ( s, List b )) -> List a -> s -> List b -> ( s, List b )
scanList f list state before =
    case list of
        [] ->
            ( state, before )

        a :: rest ->
            let
                ( newer, some ) =
                    f a state
            in
            scanList f rest newer (pushAll some before)


pushAll : List a -> List a -> List a
pushAll some before =
    case some of
        [] ->
            before

        a :: rest ->
            pushAll rest (List.push a before)


{-| Lists of `n` values, the last maybe shorter: to insert rows a thousand at a time, for example.
-}
groupsOf : Int -> Stream x a -> Stream x (List a)
groupsOf n stream =
    scan
        (\a ( count, before ) ->
            if count + 1 >= n then
                ( ( 0, [] ), [ List.push a before ] )

            else
                ( ( count + 1, List.push a before ), [] )
        )
        (\( _, before ) ->
            case before of
                [] ->
                    []

                _ ->
                    [ before ]
        )
        ( 0, [] )
        stream



-- SEVERAL


{-| One stream, and then another.
-}
append : Stream x a -> Stream x a -> Stream x a
append before after =
    case ( before, after ) of
        ( Known a, Known b ) ->
            Known (a ++ b)

        _ ->
            Stream (\scope -> appendFrom scope (Host.scope scope) after (\part -> Host.open before part))


appendFrom : Int -> Int -> Stream x a -> (Int -> Task x (Step x a)) -> Task x (Step x a)
appendFrom scope part after start =
    beforeEnd (start part) (Host.shut part |> Task.andThen (\_ -> Host.open after scope))


{-| The steps of one stream, and `last` in place of its end.
-}
beforeEnd : Task x (Step x a) -> Task x (Step x a) -> Task x (Step x a)
beforeEnd from last =
    from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        last

                    More list next ->
                        Task.succeed (More list (beforeEnd next last))

                    Bulk { pieces } ->
                        beforeEnd pieces last
            )


{-| Make a stream of each value, and give their values one stream after the other.

    Stream.fromList paths |> Stream.concatMap File.stream

-}
concatMap : (a -> Stream x b) -> Stream x a -> Stream x b
concatMap f stream =
    Stream (\scope -> concatFrom scope f (Host.open stream scope))


concatFrom : Int -> (a -> Stream x b) -> Task x (Step x a) -> Task x (Step x b)
concatFrom scope f from =
    from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        Task.succeed End

                    More list next ->
                        concatList scope f list next

                    Bulk { pieces } ->
                        concatFrom scope f pieces
            )


concatList : Int -> (a -> Stream x b) -> List a -> Task x (Step x a) -> Task x (Step x b)
concatList scope f list next =
    case list of
        [] ->
            concatFrom scope f next

        a :: rest ->
            case f a of
                Known [] ->
                    concatList scope f rest next

                Known some ->
                    Task.succeed (More some (Task.defer (\_ -> concatList scope f rest next)))

                Plain from ->
                    Task.defer (\_ -> beforeEnd from (Task.defer (\_ -> concatList scope f rest next)))

                Stream start ->
                    Task.defer
                        (\_ ->
                            let
                                part =
                                    Host.scope scope
                            in
                            beforeEnd (start part) (Host.shut part |> Task.andThen (\_ -> concatList scope f rest next))
                        )


{-| The first values of both together, then the second ones, and so on until either ends.
-}
zip : Stream x a -> Stream x b -> Stream x ( a, b )
zip one other =
    Stream
        (\scope ->
            let
                part =
                    Host.scope scope
            in
            zipFrom part [] (Host.open one part) [] (Host.open other part)
        )


{-| Values of one stream or the other, and how to go on with it.
-}
type Side x a b
    = One (List a) (Task x (Step x a))
    | Other (List b) (Task x (Step x b))


{-| The end of one side is a failure without a reason, to cancel the other, which may still wait.
-}
side : (List a -> Task x (Step x a) -> b) -> Task x (Step x a) -> Task (Maybe x) b
side give from =
    Task.mapError Just from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        Task.fail Nothing

                    More [] next ->
                        side give next

                    More list next ->
                        Task.succeed (give list next)

                    Bulk { pieces } ->
                        side give pieces
            )


zipFrom : Int -> List a -> Task x (Step x a) -> List b -> Task x (Step x b) -> Task x (Step x ( a, b ))
zipFrom part ones one others other =
    case ( ones, others ) of
        ( [], [] ) ->
            Task.concurrent [ side One one, side Other other ]
                |> Task.andThen
                    (\both ->
                        case both of
                            [ One left next, Other right more ] ->
                                Task.succeed (zipFrom part left next right more)

                            _ ->
                                Task.fail Nothing
                    )
                |> paired part

        ( [], _ ) ->
            side (\list next -> zipFrom part list next others other) one |> paired part

        ( _, [] ) ->
            side (\list next -> zipFrom part ones one list next) other |> paired part

        _ ->
            let
                n =
                    min (List.length ones) (List.length others)
            in
            Task.succeed
                (More (List.map2 Tuple.pair (List.take n ones) (List.take n others))
                    (zipFrom part (List.drop n ones) one (List.drop n others) other)
                )


paired : Int -> Task (Maybe x) (Task x (Step x a)) -> Task x (Step x a)
paired part task =
    Task.attempt task
        |> Task.andThen
            (\result ->
                case result of
                    Ok next ->
                        next

                    Err Nothing ->
                        Task.map (\_ -> End) (Host.shut part)

                    Err (Just x) ->
                        Task.fail x
            )



-- BYTES AND TEXT


{-| The lines of a text, without their ends (`\n`, `\r\n` or `\r`). Bytes that are not UTF-8 become `�`.
-}
lines : Stream x Bytes -> Stream x String
lines stream =
    Stream
        (\scope ->
            linesFrom -1 (\_ -> Task.succeed End) Bytes.empty (Host.open stream scope)
        )


{-| The same, but fails if a line is longer than so many bytes. For a text from somebody you do not trust: one line
without an end would take all memory.
-}
linesUpTo : Int -> x -> Stream x Bytes -> Stream x String
linesUpTo most tooLong stream =
    Stream
        (\scope ->
            linesFrom (max 0 most) (\_ -> Task.fail tooLong) Bytes.empty (Host.open stream scope)
        )


linesFrom : Int -> (() -> Task x (Step x String)) -> Bytes -> Task x (Step x Bytes) -> Task x (Step x String)
linesFrom most tooLong before from =
    from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        if Bytes.width before == 0 then
                            Task.succeed End

                        else if tooWide most (Bytes.width before) then
                            tooLong ()

                        else
                            Task.succeed (Host.known (Maybe.withDefault [] (linesOf -1 before)))

                    More pieces next ->
                        let
                            piece =
                                joined pieces

                            end =
                                lastByte piece 10
                        in
                        if end < 0 then
                            pending most tooLong (Bytes.append before piece) next []

                        else
                            let
                                complete =
                                    Bytes.append before (Bytes.slice 0 end piece)

                                after =
                                    Bytes.slice (end + 1) (Bytes.width piece) piece
                            in
                            case linesOf most complete of
                                Nothing ->
                                    tooLong ()

                                Just some ->
                                    pending most tooLong after next some

                    Bulk { pieces } ->
                        linesFrom most tooLong before pieces
            )


{-| Goes on with the start of a line, unless that is too long already. A `\r` at its end may be half of a line's end.
-}
pending : Int -> (() -> Task x (Step x String)) -> Bytes -> Task x (Step x Bytes) -> List String -> Task x (Step x String)
pending most tooLong after next some =
    if tooWide most (lineEnd after (Bytes.width after)) then
        tooLong ()

    else
        case some of
            [] ->
                linesFrom most tooLong after next

            _ ->
                Task.succeed (More some (linesFrom most tooLong after next))


lineEnd : Bytes -> Int -> Int
lineEnd bytes end =
    if Bytes.get (end - 1) bytes == Just 13 then
        end - 1

    else
        end


{-| The lines before a `\n`, unless one is too long. That is counted in the bytes that came, before `�` replaces any.
-}
linesOf : Int -> Bytes -> Maybe (List String)
linesOf most bytes =
    if most >= 0 && anyTooWide most bytes 0 then
        Nothing

    else
        Just (String.lines (Bytes.toStringLossy (Bytes.slice 0 (lineEnd bytes (Bytes.width bytes)) bytes)))


anyTooWide : Int -> Bytes -> Int -> Bool
anyTooWide most bytes start =
    case Bytes.indexOf newline start bytes of
        Nothing ->
            tooWide most (lineEnd bytes (Bytes.width bytes) - start)

        Just at ->
            tooWide most (lineEnd bytes at - start) || anyTooWide most bytes (at + 1)


newline : Bytes
newline =
    Bytes.fromString "\n"


tooWide : Int -> Int -> Bool
tooWide most width =
    most >= 0 && width > most


joined : List Bytes -> Bytes
joined pieces =
    case pieces of
        [ piece ] ->
            piece

        _ ->
            Bytes.concat pieces


lastByte : Bytes -> Int -> Int
lastByte (Host.Bytes bytes) byte =
    Host.lastByte bytes byte


{-| Bytes as text, a character never cut in two. Those that are not UTF-8 become `�`.
-}
text : Stream x Bytes -> Stream x String
text stream =
    walk
        (\pieces before ->
            let
                all =
                    joined (before :: pieces)

                end =
                    wholeCharacters all
            in
            ( if end == 0 then
                []

              else
                [ Bytes.toStringLossy (Bytes.slice 0 end all) ]
            , Just (Bytes.slice end (Bytes.width all) all)
            )
        )
        (\before ->
            if Bytes.width before == 0 then
                []

            else
                [ Bytes.toStringLossy before ]
        )
        Bytes.empty
        stream


{-| Where the last character begins, if some of it is missing, or else the end.
-}
wholeCharacters : Bytes -> Int
wholeCharacters bytes =
    let
        width =
            Bytes.width bytes

        -- Only a possible prefix of a character may wait for the next piece.
        start back =
            case Bytes.get (width - back) bytes of
                Nothing ->
                    width

                Just byte ->
                    if byte >= 0x80 && byte < 0xC0 && back < 3 then
                        start (back + 1)

                    else if byte < 0xC2 || byte > 0xF4 then
                        width

                    else if back == 1 then
                        width - 1

                    else if byte < 0xE0 || (back == 3 && byte < 0xF0) then
                        width

                    else
                        let
                            second =
                                Maybe.withDefault 0 (Bytes.get (width - back + 1) bytes)
                        in
                        if (byte == 0xE0 && second < 0xA0) || (byte == 0xED && second >= 0xA0) || (byte == 0xF0 && second < 0x90) || (byte == 0xF4 && second >= 0x90) then
                            width

                        else
                            width - back
    in
    start 1


{-| Fails once there are more than so many bytes.
-}
limit : Int -> x -> Stream x Bytes -> Stream x Bytes
limit most tooMany stream =
    case stream of
        Known pieces ->
            if remaining most pieces < 0 then
                fromTask (Task.fail tooMany)

            else
                stream

        Plain from ->
            Plain (limitFrom most tooMany from)

        Stream start ->
            Stream (\scope -> limitFrom most tooMany (start scope))


remaining : Int -> List Bytes -> Int
remaining most pieces =
    List.foldl (\piece n -> n - Bytes.width piece) most pieces


limitFrom : Int -> x -> Task x (Step x Bytes) -> Task x (Step x Bytes)
limitFrom left tooMany from =
    from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        Task.succeed End

                    More pieces next ->
                        let
                            still =
                                remaining left pieces
                        in
                        if still < 0 then
                            Task.fail tooMany

                        else
                            Task.succeed (More pieces (limitFrom still tooMany next))

                    Bulk { most, pieces } ->
                        if most >= 0 && most <= left then
                            Task.succeed step

                        else
                            limitFrom left tooMany pieces
            )



-- AT THE SAME TIME


{-| Run a task for each value, at most `n` at the same time, and give the results in the order of the values.

    Stream.fromList urls
        |> Stream.mapTask 8 fetch
        |> Stream.forEach save

If one fails, the stream fails and the others are cancelled.

-}
mapTask : Int -> (a -> Task x b) -> Stream x a -> Stream x b
mapTask n f stream =
    if n <= 1 then
        Stream (\scope -> oneByOne f (Host.open stream scope))

    else
        Stream
            (\scope ->
                Host.Task
                    (\ok _ ->
                        let
                            some =
                                Host.latch scope

                            room =
                                Host.latch scope

                            fibers =
                                Host.band scope

                            work : Work x b
                            work =
                                Work { fibers = fibers, some = some, room = room, most = n }

                            _ =
                                putSlots work { slots = [], begun = 0, given = 0, end = Nothing }

                            _ =
                                Host.fork fibers -1 (\_ _ -> feed work f stream)
                        in
                        ok (More [] (results work))
                    )
            )


oneByOne : (a -> Task x b) -> Task x (Step x a) -> Task x (Step x b)
oneByOne f from =
    from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        Task.succeed End

                    More list next ->
                        oneByOneList f list next

                    Bulk { pieces } ->
                        oneByOne f pieces
            )


oneByOneList : (a -> Task x b) -> List a -> Task x (Step x a) -> Task x (Step x b)
oneByOneList f list next =
    case list of
        [] ->
            oneByOne f next

        a :: rest ->
            Task.map (\b -> More [ b ] (Task.defer (\_ -> oneByOneList f rest next))) (f a)


{-| The group of a `mapTask`, the latch that tells of a result, the one that another task may begin, and how many at
once. Its type says what the group shares (`Slots x b`), which the runtime does not check.
-}
type Work x b
    = Work { fibers : Int, some : Int, room : Int, most : Int }


{-| Results from the one with number `given` on, those that are there, the number of tasks begun, and how it all ended.
-}
type alias Slots x b =
    { slots : List (Maybe b), begun : Int, given : Int, end : Maybe (Result x ()) }


slotsOf : Work x b -> Slots x b
slotsOf (Work { fibers }) =
    Host.shared fibers


putSlots : Work x b -> Slots x b -> Int
putSlots (Work { fibers }) slots =
    Host.share fibers slots


{-| Begins the tasks, each once there is room.
-}
feed : Work x b -> (a -> Task x b) -> Stream x a -> Int
feed work f stream =
    let
        (Host.Task run) =
            Host.running stream (feedFrom work f)
    in
    run (\_ -> ends work (Ok ())) (\x -> ends work (Err x))


feedFrom : Work x b -> (a -> Task x b) -> Task x (Step x a) -> Task x ()
feedFrom work f from =
    from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        Task.succeed ()

                    More list next ->
                        feedList work f list |> Task.andThen (\_ -> feedFrom work f next)

                    Bulk { pieces } ->
                        feedFrom work f pieces
            )


feedList : Work x b -> (a -> Task x b) -> List a -> Task x ()
feedList work f list =
    case list of
        [] ->
            Task.succeed ()

        a :: rest ->
            begin work (f a) |> Task.andThen (\_ -> feedList work f rest)


begin : Work x b -> Task x b -> Task x ()
begin work task =
    Host.Task (\ok _ -> beginNow work task ok)


beginNow : Work x b -> Task x b -> (() -> Int) -> Int
beginNow ((Work { fibers, room, most }) as work) ((Host.Task run) as task) ok =
    let
        now =
            slotsOf work
    in
    if now.begun - now.given >= most then
        let
            _ =
                putSlots work now
        in
        Host.await room (\_ _ -> beginNow work task ok)

    else
        let
            i =
                now.begun

            _ =
                putSlots work { now | slots = List.push Nothing now.slots, begun = i + 1 }

            _ =
                Host.fork fibers -1 (\_ _ -> run (\b -> done work i b) (\x -> ends work (Err x)))
        in
        ok ()


done : Work x b -> Int -> b -> Int
done ((Work { some }) as work) i b =
    let
        now =
            slotsOf work

        _ =
            putSlots work { now | slots = List.set (i - now.given) (Just b) now.slots }
    in
    if i == now.given then
        Host.tell some

    else
        0


{-| A failure is the end at once; that nothing more comes, only after all results.
-}
ends : Work x b -> Result x () -> Int
ends ((Work { some }) as work) how =
    let
        now =
            slotsOf work

        end =
            case now.end of
                Just (Err x) ->
                    Just (Err x)

                _ ->
                    Just how

        _ =
            putSlots work { now | end = end }
    in
    Host.tell some


results : Work x b -> Task x (Step x b)
results work =
    Host.Task (\ok err -> resultsNow work ok err)


resultsNow : Work x b -> (Step x b -> Int) -> (x -> Int) -> Int
resultsNow ((Work latches) as work) ok err =
    let
        now =
            slotsOf work
    in
    case now.end of
        Just (Err x) ->
            let
                _ =
                    putSlots work now
            in
            err x

        _ ->
            case present now.slots [] of
                [] ->
                    let
                        ended =
                            isJust now.end && now.begun == now.given

                        _ =
                            putSlots work now
                    in
                    if ended then
                        ok End

                    else
                        Host.await latches.some (\_ _ -> resultsNow work ok err)

                some ->
                    let
                        n =
                            List.length some

                        _ =
                            putSlots work { now | slots = List.drop n now.slots, given = now.given + n }

                        _ =
                            Host.tell latches.room
                    in
                    ok (More some (results work))


present : List (Maybe a) -> List a -> List a
present slots some =
    case slots of
        (Just a) :: rest ->
            present rest (List.push a some)

        _ ->
            some


{-| Let the stream run ahead of whoever takes its values, by about `n` of them. Without this each side waits while the
other works.
-}
buffer : Int -> Stream x a -> Stream x a
buffer n stream =
    case stream of
        Known _ ->
            stream

        _ ->
            together (max 1 n) [ stream ]


{-| The values of several streams, each as it comes. It ends when all have, and fails with the first that does.
-}
merge : List (Stream x a) -> Stream x a
merge streams =
    together 1 streams


{-| What streams running beside have given that is not taken yet, how many still run, those that wait for it to be
taken, and a failure.
-}
type alias Pile x a =
    { values : List a, live : Int, full : List Int, failed : Maybe x }


{-| Their group, whose type says what it shares (`Pile x a`), and the latch that tells of a value or an end.
-}
type Heap x a
    = Heap Int Int


together : Int -> List (Stream x a) -> Stream x a
together most streams =
    Stream
        (\scope ->
            Host.Task
                (\ok _ ->
                    let
                        some =
                            Host.latch scope

                        rooms =
                            List.map (\stream -> ( Host.latch scope, stream )) streams

                        fibers =
                            Host.band scope

                        heap : Heap x a
                        heap =
                            Heap fibers some

                        _ =
                            share heap { values = [], live = List.length streams, full = [], failed = Nothing }

                        _ =
                            startAll heap most rooms
                    in
                    ok (More [] (taken heap))
                )
        )


share : Heap x a -> Pile x a -> Int
share (Heap fibers _) values =
    Host.share fibers values


startAll : Heap x a -> Int -> List ( Int, Stream x a ) -> Int
startAll ((Heap fibers _) as heap) most rooms =
    case rooms of
        [] ->
            0

        ( room, stream ) :: rest ->
            let
                (Host.Task run) =
                    Host.running stream (pileFrom heap room most)

                _ =
                    Host.fork fibers -1 (\_ _ -> run (\_ -> leaves heap Nothing) (\x -> leaves heap (Just x)))
            in
            startAll heap most rest


leaves : Heap x a -> Maybe x -> Int
leaves ((Heap _ some) as heap) failed =
    let
        now =
            pile heap

        _ =
            share heap
                { now
                    | live = now.live - 1
                    , failed =
                        if isJust now.failed then
                            now.failed

                        else
                            failed
                }
    in
    Host.tell some


pile : Heap x a -> Pile x a
pile (Heap fibers _) =
    Host.shared fibers


pileFrom : Heap x a -> Int -> Int -> Task x (Step x a) -> Task x ()
pileFrom heap room most from =
    from
        |> Task.andThen
            (\step ->
                case step of
                    End ->
                        Task.succeed ()

                    More list next ->
                        Host.Task (\ok _ -> pileUp heap room most list ok)
                            |> Task.andThen (\_ -> pileFrom heap room most next)

                    Bulk { pieces } ->
                        pileFrom heap room most pieces
            )


pileUp : Heap x a -> Int -> Int -> List a -> (() -> Int) -> Int
pileUp ((Heap _ some) as heap) room most list ok =
    let
        now =
            pile heap

        values =
            case now.values of
                [] ->
                    list

                _ ->
                    pushAll list now.values

        full =
            List.length values >= most

        _ =
            share heap
                { now
                    | values = values
                    , full =
                        if full then
                            room :: now.full

                        else
                            now.full
                }

        _ =
            Host.tell some
    in
    if full then
        Host.await room (\_ _ -> ok ())

    else
        ok ()


taken : Heap x a -> Task x (Step x a)
taken heap =
    Host.Task (\ok err -> takenNow heap ok err)


takenNow : Heap x a -> (Step x a -> Int) -> (x -> Int) -> Int
takenNow ((Heap _ some) as heap) ok err =
    let
        now =
            pile heap
    in
    case now.values of
        [] ->
            let
                _ =
                    share heap now
            in
            case now.failed of
                Just x ->
                    err x

                Nothing ->
                    if now.live == 0 then
                        ok End

                    else
                        Host.await some (\_ _ -> takenNow heap ok err)

        values ->
            let
                _ =
                    share heap { now | values = [], full = [] }
            in
            case now.failed of
                Just x ->
                    -- A busy producer could otherwise keep refilling the pile forever.
                    ok (More values (Task.fail x))

                Nothing ->
                    let
                        _ =
                            List.foldl (\room _ -> Host.tell room) 0 now.full
                    in
                    ok (More values (taken heap))


{-| Fails if nothing comes for so many milliseconds.
-}
timeout : Float -> x -> Stream x a -> Stream x a
timeout ms tooLate stream =
    Stream (\scope -> timeoutFrom ms tooLate (Host.open stream scope))


timeoutFrom : Float -> x -> Task x (Step x a) -> Task x (Step x a)
timeoutFrom ms tooLate from =
    Task.timeout ms from
        |> Task.andThen
            (\got ->
                case got of
                    Nothing ->
                        Task.fail tooLate

                    Just End ->
                        Task.succeed End

                    Just (More list next) ->
                        Task.succeed (More list (timeoutFrom ms tooLate next))

                    Just (Bulk { pieces }) ->
                        timeoutFrom ms tooLate pieces
            )



-- ERRORS


{-| Change what a stream fails with.
-}
mapError : (x -> y) -> Stream x a -> Stream y a
mapError f stream =
    case stream of
        Known list ->
            Known list

        Plain from ->
            Plain (mapErrorFrom f from)

        Stream start ->
            Stream (\scope -> mapErrorFrom f (start scope))


mapErrorFrom : (x -> y) -> Task x (Step x a) -> Task y (Step y a)
mapErrorFrom f from =
    Task.mapError f from
        |> Task.map
            (\step ->
                case step of
                    End ->
                        End

                    More list next ->
                        More list (mapErrorFrom f next)

                    Bulk bulk ->
                        Bulk
                            { from = bulk.from
                            , most = bulk.most
                            , failure = \code -> Maybe.map f (bulk.failure code)
                            , pieces = mapErrorFrom f bulk.pieces
                            , whole = Maybe.map (Task.mapError f) bulk.whole
                            }
            )


{-| Go on with another stream if one fails: with nothing, to end quietly, or with the rest from somewhere else.
-}
onError : (x -> Stream y a) -> Stream x a -> Stream y a
onError f stream =
    Stream
        (\scope ->
            let
                part =
                    Host.scope scope
            in
            onErrorFrom scope part f (Host.open stream part)
        )


onErrorFrom : Int -> Int -> (x -> Stream y a) -> Task x (Step x a) -> Task y (Step y a)
onErrorFrom scope part f from =
    Task.attempt from
        |> Task.andThen
            (\got ->
                case got of
                    Ok End ->
                        Task.succeed End

                    Ok (More list next) ->
                        Task.succeed (More list (onErrorFrom scope part f next))

                    Ok (Bulk { pieces }) ->
                        onErrorFrom scope part f pieces

                    Err x ->
                        Host.shut part |> Task.andThen (\_ -> Host.open (f x) scope)
            )


isJust : Maybe a -> Bool
isJust maybe =
    case maybe of
        Just _ ->
            True

        Nothing ->
            False
