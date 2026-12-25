module Task exposing
    ( Task, succeed, fail
    , map, map2, map3, andThen, sequence
    , onError, mapError, attempt
    , concurrent, race, timeout, sleep
    , finally, bracket, defer
    )

{-| A `Task` is an asynchronous computation: it gives a value or fails, some time after it starts.

A task is a description. Nothing happens until it is run, by being `main` or a part of it, and one that is
run twice does its work twice.

@docs Task, succeed, fail


# Chains

@docs map, map2, map3, andThen, sequence


# Errors

@docs onError, mapError, attempt


# Many at once

@docs concurrent, race, timeout, sleep


# Cleaning up

@docs finally, bracket, defer

-}

import Basics exposing (..)
import Elm.Kernel.Host
import Host exposing (step)
import List exposing ((::))
import Maybe exposing (Maybe(..))
import Result exposing (Result(..))
import String exposing (String)


{-| A computation that gives an `a` or fails with an `x`. A task of type `Task x a` for any `x` cannot fail.
-}
type alias Task x a =
    Host.Task x a


{-| A task that gives `a` at once.
-}
succeed : a -> Task x a
succeed a =
    Host.Task (\ok _ -> ok a)


{-| A task that fails at once.
-}
fail : x -> Task x a
fail x =
    Host.Task (\_ err -> err x)


-- A prebuilt chain grows the stack on the way in as well as on the way
-- back through its callbacks. Bound both with the fiber's step budget.
start : ((a -> Int) -> (x -> Int) -> Int) -> (a -> Int) -> (x -> Int) -> Int
start run ok err =
    step (\_ -> run ok err)


{-| Change what a task gives.
-}
map : (a -> b) -> Task x a -> Task x b
map f (Host.Task run) =
    Host.Task (\ok err -> start run (\a -> step (\_ -> ok (f a))) err)


{-| Combine what two tasks give. The second starts when the first has ended.
-}
map2 : (a -> b -> c) -> Task x a -> Task x b -> Task x c
map2 f (Host.Task first) (Host.Task second) =
    Host.Task (\ok err -> start first (\a -> second (\b -> step (\_ -> ok (f a b))) err) err)


{-| Combine what three tasks give, one after the other.
-}
map3 : (a -> b -> c -> d) -> Task x a -> Task x b -> Task x c -> Task x d
map3 f first second third =
    map2 (\g c -> g c) (map2 f first second) third


{-| Go on with a task made from what the first gives.

    File.read "name.txt"
        |> Task.andThen Console.print

-}
andThen : (a -> Task x b) -> Task x a -> Task x b
andThen f (Host.Task run) =
    Host.Task
        (\ok err ->
            start run
                (\a ->
                    step
                        (\_ ->
                            let
                                (Host.Task next) =
                                    f a
                            in
                            next ok err
                        )
                )
                err
        )


{-| Run tasks one after the other. The first to fail is the last to run.
-}
sequence : List (Task x a) -> Task x (List a)
sequence tasks =
    sequenceHelp tasks []


sequenceHelp : List (Task x a) -> List a -> Task x (List a)
sequenceHelp tasks results =
    case tasks of
        [] ->
            succeed results

        task :: rest ->
            andThen (\a -> sequenceHelp rest (List.push a results)) task


{-| Go on with another task if the first fails.
-}
onError : (x -> Task y a) -> Task x a -> Task y a
onError f (Host.Task run) =
    Host.Task
        (\ok err ->
            start run ok
                (\x ->
                    step
                        (\_ ->
                            let
                                (Host.Task next) =
                                    f x
                            in
                            next ok err
                        )
                )
        )


{-| Change what a task fails with.

    File.read "name.txt"
        |> Task.mapError File.errorToString

-}
mapError : (x -> y) -> Task x a -> Task y a
mapError f (Host.Task run) =
    Host.Task (\ok err -> start run ok (\x -> step (\_ -> err (f x))))


{-| A task that never fails, and gives how another one ended.
-}
attempt : Task x a -> Task y (Result x a)
attempt (Host.Task run) =
    Host.Task (\ok _ -> run (\a -> ok (Ok a)) (\x -> ok (Err x)))


{-| Run tasks at the same time, and give their results in the order of the list. If one fails, the others are
cancelled, and it fails so once they have cleaned up.
-}
concurrent : List (Task x a) -> Task x (List a)
concurrent tasks =
    Host.Task
        (\ok err ->
            let
                group =
                    Host.group 0

                _ =
                    hold group (unknown tasks)

                _ =
                    startAll group err 0 tasks
            in
            Host.join group (\_ _ -> ok (List.filterMap identity (held group)))
        )


{-| No results yet. Its type says of what, which the runtime does not check: how a value is laid out follows
from its type.
-}
unknown : List (Task x a) -> List (Maybe a)
unknown tasks =
    List.repeat (List.length tasks) Nothing


startAll : Int -> (x -> Int) -> Int -> List (Task x a) -> Int
startAll group err i tasks =
    case tasks of
        [] ->
            0

        (Host.Task run) :: rest ->
            let
                _ =
                    Host.fork group
                        -1
                        (\_ _ ->
                            run
                                (\a -> hold group (List.set i (Just a) (held group)))
                                (\x -> Host.settle group (\_ _ -> err x))
                        )
            in
            startAll group err (i + 1) rest


{-| A group holds its results as a function: the runtime needs to know nothing of their type.
-}
hold : Int -> List (Maybe a) -> Int
hold group results =
    let
        give : () -> List (Maybe a)
        give _ =
            results
    in
    Elm.Kernel.Host.hold group give


held : Int -> List (Maybe a)
held group =
    let
        give : () -> List (Maybe a)
        give =
            Elm.Kernel.Host.held group
    in
    give ()


{-| Run tasks at the same time, and end as the first of them does, whether it failed or not. The others are
cancelled, and clean up first.
-}
race : Task x a -> List (Task x a) -> Task x a
race first others =
    Host.Task
        (\ok err ->
            let
                group =
                    Host.group 0

                _ =
                    raceAll group ok err (first :: others)
            in
            Host.join group (\_ _ -> 0)
        )


raceAll : Int -> (a -> Int) -> (x -> Int) -> List (Task x a) -> Int
raceAll group ok err tasks =
    case tasks of
        [] ->
            0

        (Host.Task run) :: rest ->
            let
                _ =
                    Host.fork group
                        -1
                        (\_ _ ->
                            run
                                (\a -> Host.settle group (\_ _ -> ok a))
                                (\x -> Host.settle group (\_ _ -> err x))
                        )
            in
            raceAll group ok err rest


{-| Give a task so many milliseconds. If the timer wins, cancel the task and give `Nothing`.
The first to finish on the event loop wins. Directly nested timeouts pass a finished result
out together, so a timeout around a timeout cannot discard a completed `Cell.wait`.
Further work inside the timeout, such as an `andThen`, can still be cancelled.
-}
timeout : Float -> Task x a -> Task x (Maybe a)
timeout ms (Host.Task run) =
    Host.Task
        (\ok err ->
            let
                group =
                    Host.group 0

                -- Settle in the step that gets the answer. Even a map can yield.
                _ =
                    Host.fork group
                        -1
                        (\_ _ ->
                            run
                                (\a -> Host.settle group (\_ _ -> ok (Just a)))
                                (\x -> Host.settle group (\_ _ -> err x))
                        )

                _ =
                    Host.fork group -1 (\_ _ -> Host.sleep ms (\_ _ -> Host.settle group (\_ _ -> ok Nothing)))
            in
            Host.join group (\_ _ -> 0)
        )


{-| Wait for so many milliseconds.
-}
sleep : Float -> Task x ()
sleep ms =
    Host.Task (\ok _ -> Host.sleep ms (\_ _ -> ok ()))


{-| Run a task, then a last one, exactly once and not interrupted: whether the first ended, failed or was
cancelled.
-}
finally : Task Never () -> Task x a -> Task x a
finally last (Host.Task run) =
    Host.Task (\ok err -> guarded last run ok err)


guarded : Task Never () -> ((a -> Int) -> (x -> Int) -> Int) -> (a -> Int) -> (x -> Int) -> Int
guarded (Host.Task last) run ok err =
    let
        end : (() -> Int) -> Int
        end next =
            let
                _ =
                    Host.pop 0

                _ =
                    Host.mask 1
            in
            last
                (\_ ->
                    if Host.mask -1 == 0 then
                        next ()

                    else
                        0
                )
                never

        _ =
            Host.push (\_ _ -> last (\_ -> 0) never)
    in
    run (\a -> end (\_ -> ok a)) (\x -> end (\_ -> err x))


{-| Get something, use it, and give it back whatever happens. Getting it is not interrupted, so what was
got is always given back.

    Task.bracket (File.openRead path) closeIt readIt

-}
bracket : Task x r -> (r -> Task Never ()) -> (r -> Task x a) -> Task x a
bracket (Host.Task get) giveBack use =
    Host.Task
        (\ok err ->
            let
                _ =
                    Host.mask 1
            in
            get
                (\r ->
                    let
                        cancelled =
                            Host.mask -1
                    in
                    guarded (giveBack r)
                        (\done failed ->
                            -- Install the release even if cancellation arrived during acquisition.
                            if cancelled /= 0 then
                                0

                            else
                                let
                                    (Host.Task run) =
                                        use r
                                in
                                run done failed
                        )
                        ok
                        err
                )
                (\x ->
                    if Host.mask -1 == 0 then
                        err x

                    else
                        0
                )
        )


{-| A task made anew each time it runs, so the calls in it are too.

    Task.defer (\_ -> Console.print (String.fromInt (Time.posixToMillis (Time.now ()))))

-}
defer : (() -> Task x a) -> Task x a
defer make =
    Host.Task
        (\ok err ->
            let
                (Host.Task run) =
                    make ()
            in
            run ok err
        )
