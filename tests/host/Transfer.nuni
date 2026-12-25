module Main exposing (main)

{-| Bytes the system moves itself: between files, connections, programs and standard input and output, all of them and
in their order. -}

import Bytes exposing (Bytes)
import Console
import Env
import File
import Process
import Sink
import Stream exposing (Stream)
import Task exposing (Task)
import Tcp


data : String
data =
    String.repeat 400000 "abcdef"


file : Task File.Error a -> Task String a
file =
    Task.mapError File.errorToString


show : String -> Task String a -> Task x ()
show name task =
    Task.attempt task |> Task.andThen (\result -> Console.print (name ++ " " ++ Debug.toString result))


same : String -> String -> Task String Bool
same path text =
    file (File.read path) |> Task.map ((==) text)


copy : String -> Task String Bool
copy text =
    file (File.write "from" text)
        |> Task.andThen (\_ -> file (File.stream "from" |> Stream.into (File.sink "to")))
        |> Task.andThen (\_ -> same "to" text)


connect : Int -> (Tcp.Connection -> Task String a) -> Task String a
connect port_ =
    Tcp.connect { host = "127.0.0.1", port_ = port_ } Tcp.errorToString


received : Tcp.Connection -> Task String Bytes
received connection =
    Task.mapError Stream.errorToString (Stream.collect connection.input)


{-| Sends all that comes back. -}
echo : Tcp.Connection -> Task Never ()
echo connection =
    connection.input |> Stream.into connection.output |> Task.onError (\_ -> Task.succeed ())


{-| Sends a file, slowly taken: more than the system keeps for a connection. -}
give : Tcp.Connection -> Task Never ()
give connection =
    File.stream "from"
        |> Stream.mapError File.errorToString
        |> Stream.into (Sink.mapError Stream.errorToString connection.output)
        |> Task.onError (\_ -> Task.succeed ())


sent : Tcp.Connection -> Task String ()
sent connection =
    File.stream "from"
        |> Stream.mapError File.errorToString
        |> Stream.into (Sink.mapError Stream.errorToString connection.output)
        |> Task.andThen (\_ -> Tcp.finish connection)


serving : Int -> (Tcp.Connection -> Task Never ()) -> Task String a -> Task String a
serving port_ handler task =
    Task.race (Task.sleep 5 |> Task.andThen (\_ -> task))
        [ Tcp.listen { host = "127.0.0.1", port_ = port_, limit = 9 } handler |> Task.mapError Tcp.errorToString |> Task.andThen (\_ -> Task.fail "the server ended")
        ]


main : Task String ()
main =
    let
        port_ =
            Env.arguments |> List.head |> Maybe.andThen String.toInt |> Maybe.withDefault 0
    in
    Console.readLine
        |> Task.andThen (\_ -> Console.write "before:")
        |> Task.andThen (\_ -> Console.stdin |> Stream.into Console.stdout)
        |> Task.andThen (\_ -> Console.print ":after")
        |> Task.andThen
            (\_ ->
                Task.sequence
                    [ show "empty" (copy "")
                    , show "long" (copy data)
                    , show "of the kernel" (file (File.stream "/proc/self/status" |> Stream.into (File.sink "status")) |> Task.andThen (\_ -> file (File.info "status")) |> Task.map (\info -> info.size > 100))
                    , show "to the end of one"
                        (file (File.stream "from" |> Stream.into (File.appending "to")) |> Task.andThen (\_ -> same "to" (data ++ data)))
                    , show "both ways at once"
                        (serving port_ echo (connect port_ (\c -> Task.concurrent [ Task.map (\_ -> Bytes.empty) (sent c), received c ] |> Task.map (\all -> List.map (\b -> Bytes.toString b == Just data) all))))
                    , show "a slow taker"
                        (serving port_
                            give
                            (connect port_ (\c -> c.input |> Stream.mapTask 1 (\b -> Task.map (\_ -> Bytes.width b) (Task.sleep 1)) |> Stream.fold (+) 0 |> Task.mapError Stream.errorToString))
                        )
                    , show "to a file" (serving port_ give (connect port_ (\c -> c.input |> Stream.mapError Stream.errorToString |> Stream.into (Sink.mapError File.errorToString (File.sink "got")))) |> Task.andThen (\_ -> same "got" data))
                    , show "one leaves" (serving port_ give (Task.sequence (List.map (\_ -> connect port_ (\c -> Stream.first c.input |> Task.mapError Stream.errorToString)) (List.range 1 20))) |> Task.map List.length)
                    , show "cancelled" (serving port_ (\_ -> Task.sleep 1.0e9) (Task.timeout 20 (connect port_ (\c -> c.input |> Stream.into c.output |> Task.mapError Stream.errorToString))))
                    , show "through a program" (file (File.write "from" data) |> Task.andThen (\_ -> Process.start "cat" [] Process.errorToString (\cat -> Task.concurrent [ File.stream "from" |> Stream.mapError File.errorToString |> Stream.into (Sink.mapError Stream.errorToString cat.stdin), cat.stdout |> Stream.mapError Stream.errorToString |> Stream.into (Sink.mapError File.errorToString (File.sink "got2")) ])) |> Task.andThen (\_ -> same "got2" data))
                    , show "no reader" (Stream.into (File.sink "/proc/version") (File.stream "from") |> file)
                    ]
            )
        |> Task.map (\_ -> ())
