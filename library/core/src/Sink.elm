module Sink exposing (Sink, write, open, lines, text, map, mapError, forEach)

{-| Where the values of a stream go: a file, a connection, standard output. `Stream.into` runs a stream into one.

    Stream.fromList names
        |> Stream.into (Sink.lines Console.stdout)

As a stream does, a sink opens what it needs when it is used, and closes it whatever happens. It takes values only as
fast as it can write them.

@docs Sink, write, open, lines, text, map, mapError, forEach

-}

import Basics exposing (..)
import Bytes
import Cell
import Host exposing (Bytes, Sink(..), Task)
import List
import Maybe exposing (Maybe(..))
import String exposing (String)
import Task


{-| Takes values `a`, and may fail with `x`.
-}
type alias Sink x a =
    Host.Sink x a


{-| Give one value to a sink: a message to a connection, for example.

    connection.output |> Sink.write (Bytes.fromString "hello\n")

-}
write : a -> Sink x a -> Task x ()
write a (Sink start) =
    Host.scoped
        (\scope ->
            start scope
                |> Task.andThen (\drain -> Task.andThen (\_ -> drain.end) (drain.put [ a ]))
        )


{-| Keep a sink open while a task uses it, any number of times and from several tasks at once. Without this, a file is
opened and closed for each use.

    Sink.open (File.appending "requests.log")
        (\log -> serve (\request -> log |> Sink.lines |> Sink.write request.path))

-}
open : Sink x a -> (Sink x a -> Task x b) -> Task x b
open (Sink start) use =
    Host.scoped
        (\scope ->
            start scope
                |> Task.andThen
                    (\drain ->
                        Cell.new True
                            |> Task.andThen
                                (\free ->
                                    use (Sink (\_ -> Task.succeed { drain | to = -1, put = oneAtATime free drain.put, end = Task.succeed () }))
                                )
                            |> Task.andThen (\b -> Task.map (\_ -> b) drain.end)
                    )
        )


{-| A descriptor has room for one writer. The turn is given back whatever happens to it.
-}
oneAtATime : Cell.Cell Bool -> (List a -> Task x ()) -> List a -> Task x ()
oneAtATime free put list =
    Task.map2 (\_ _ -> ())
        (Cell.wait (\ready -> if ready then Just ( False, () ) else Nothing) free)
        (Task.finally (Cell.update (\_ -> ( True, () )) free) (put list))


changed : (List b -> List a) -> Sink x a -> Sink x b
changed f (Sink start) =
    Sink
        (\scope ->
            Task.map
                (\drain -> { to = -1, failure = drain.failure, put = \list -> drain.put (f list), end = drain.end })
                (start scope)
        )


{-| Each string as a line, with an end.
-}
lines : Sink x Bytes -> Sink x String
lines sink =
    changed (\list -> [ Bytes.fromString (List.foldl (\line before -> before ++ line ++ "\n") "" list) ]) sink


{-| Strings as they are, one after the other.
-}
text : Sink x Bytes -> Sink x String
text sink =
    changed (\list -> [ Bytes.fromString (String.concat list) ]) sink


{-| Change values before they go into a sink.
-}
map : (b -> a) -> Sink x a -> Sink x b
map f sink =
    changed (List.map f) sink


{-| Change what a sink fails with.
-}
mapError : (x -> y) -> Sink x a -> Sink y a
mapError f (Sink start) =
    Sink
        (\scope ->
            start scope
                |> Task.mapError f
                |> Task.map
                    (\drain ->
                        { to = drain.to
                        , failure = \code -> f (drain.failure code)
                        , put = \list -> Task.mapError f (drain.put list)
                        , end = Task.mapError f drain.end
                        }
                    )
        )


{-| A sink that runs a task for each value.
-}
forEach : (a -> Task x ()) -> Sink x a
forEach f =
    Sink
        (\_ ->
            Task.succeed
                { to = -1
                , failure = \_ -> Host.exit 1
                , put = \list -> each f list
                , end = Task.succeed ()
                }
        )


each : (a -> Task x ()) -> List a -> Task x ()
each f list =
    case list of
        [] ->
            Task.succeed ()

        a :: rest ->
            Task.andThen (\_ -> each f rest) (f a)
