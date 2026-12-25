module Main exposing (main)

import Bytes
import Console
import Env
import Sink
import Stream
import Task exposing (Task)
import Tcp


names : List String
names =
    List.map (\n -> String.repeat 5 (String.fromInt n)) (List.range 1 200)


talk : Int -> Task String Int
talk port_ =
    Tcp.connect { host = "127.0.0.1", port_ = port_ } Tcp.errorToString
        (\c -> Sink.write (Bytes.fromString "hi") c.output |> Task.andThen (\_ -> Tcp.finish c |> Task.andThen (\_ -> Task.succeed 1)) |> Task.mapError Stream.errorToString)
        |> Task.onError (\_ -> Task.succeed 0)


once : Int -> Task String ()
once n =
    let
        port_ = Maybe.withDefault 0 (Maybe.andThen String.toInt (List.head Env.arguments))
        extra = List.map (\s -> s ++ String.fromInt n) names
        server =
            Tcp.listen { host = "127.0.0.1", port_ = port_, limit = 1 + modBy 9 n }
                (\c -> Sink.write (Bytes.fromString (String.join "," (List.take 50 extra))) c.output
                    |> Task.andThen (\_ -> Task.sleep (toFloat (modBy 4 n)))
                    |> Task.onError (\_ -> Task.succeed ()))
                |> Task.mapError Tcp.errorToString
    in
    Task.race server [ Task.concurrent (List.map (\_ -> talk port_) (List.range 1 12)) |> Task.andThen (\_ -> Task.sleep (toFloat (modBy 3 n))) ]


loop : Int -> Task String ()
loop n =
    if n == 0 then
        Console.print "done"

    else
        once n |> Task.andThen (\_ -> loop (n - 1))


main : Task String ()
main =
    loop 300
