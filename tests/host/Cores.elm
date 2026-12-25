module Main exposing (main)

import Bytes exposing (Bytes)
import Console
import Env
import File
import Sink exposing (Sink)
import Stream
import Task exposing (Task)
import Tcp


type Tree
    = Leaf
    | Node Tree Int Tree


build : Int -> Tree
build depth =
    if depth == 0 then
        Leaf

    else
        Node (build (depth - 1)) depth (build (depth - 1))


sum : Tree -> Int
sum tree =
    case tree of
        Leaf ->
            0

        Node left n right ->
            sum left + n + sum right


{-| Reads it twice, so that it has to be there. -}
used : Tree -> Int
used tree =
    sum tree + sum (mirror tree)


mirror : Tree -> Tree
mirror tree =
    case tree of
        Leaf ->
            Leaf

        Node left n right ->
            Node (mirror right) n (mirror left)


lines : Int -> Task x ()
lines n =
    if n == 0 then
        Task.succeed ()

    else
        Console.print "0123456789" |> Task.andThen (\_ -> lines (n - 1))


{-| Holds its connection until it has the rest, so that each of the eight has a core. -}
handle : Sink String Bytes -> Tcp.Connection -> Task Never ()
handle log connection =
    Stream.first connection.input
        |> Task.andThen (\asked -> Sink.write (Bytes.fromString (String.fromInt (used (build (20 + width asked))))) connection.output)
        |> Task.onError (\_ -> Task.succeed ())
        |> Task.andThen (\_ -> lines 2000)
        |> Task.andThen (\_ -> Sink.write (Bytes.fromString "one of the eight\n") log |> Task.onError (\_ -> Task.succeed ()))


width : Maybe Bytes -> Int
width =
    Maybe.map Bytes.width >> Maybe.withDefault 0


ask : Tcp.Connection -> Task String ()
ask connection =
    Sink.write (Bytes.fromString "x") connection.output
        |> Task.andThen (\_ -> Stream.collect connection.input)
        |> Task.map (\_ -> ())
        |> Task.mapError Stream.errorToString


{-| Opens `n` connections, then asks on each, the last first. -}
clients : Int -> Int -> Task String ()
clients port_ n =
    if n == 0 then
        Task.succeed ()

    else
        Tcp.connect { host = "127.0.0.1", port_ = port_ }
            Tcp.errorToString
            (\connection -> clients port_ (n - 1) |> Task.andThen (\_ -> ask connection))


peak : String -> String
peak status =
    String.lines status
        |> List.filter (String.startsWith "VmHWM")
        |> String.concat
        |> String.filter Char.isDigit


main : Task String ()
main =
    let
        port_ =
            Maybe.withDefault 0 (Maybe.andThen String.toInt (List.head Env.arguments))
    in
    Sink.open (Sink.mapError File.errorToString (File.sink "cores.log"))
        (\log ->
            Task.race
                (Tcp.listen { host = "127.0.0.1", port_ = port_, limit = 20 } (handle log) |> Task.mapError Tcp.errorToString)
                [ clients port_ 8 ]
                |> Task.andThen (\_ -> Sink.write (Bytes.fromString "still") log)
        )
        |> Task.andThen (\_ -> File.read "/proc/self/status" |> Task.mapError File.errorToString)
        |> Task.andThen (\status -> Console.print ("open " ++ peak status))
