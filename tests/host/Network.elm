module Main exposing (main)

-- A server and its clients in one program.

import Bytes
import Console
import Env
import Http
import Sink
import Stream
import Task exposing (Task)
import Tcp


then_ : Task x b -> Task x a -> Task x b
then_ next =
    Task.andThen (\_ -> next)


ask : Int -> String -> Task String String
ask port_ request =
    Tcp.connect { host = "localhost", port_ = port_ }
        Tcp.errorToString
        (\c ->
            Sink.write (Bytes.fromString request) c.output
                |> then_ (Stream.collect c.input)
                |> Task.mapError Stream.errorToString
                |> Task.map Bytes.toStringLossy
        )


get : String -> String
get path =
    "GET " ++ path ++ " HTTP/1.1\u{000D}\nHost: x\u{000D}\nConnection: close\u{000D}\n\u{000D}\n"


last : String -> String
last response =
    String.lines response |> List.reverse |> List.head |> Maybe.withDefault ""


handler : Http.Request -> Task Never Http.Response
handler request =
    case Http.segments request of
        [ "slow" ] ->
            Task.sleep 5000 |> Task.map (\_ -> Http.text "slow") |> Task.finally (Console.print "cancelled")

        [ "echo" ] ->
            Http.readBytes 100 request |> Task.map (Http.bytes "text/plain") |> Task.onError Task.succeed

        [ "wait", ms ] ->
            Task.sleep (Maybe.withDefault 0 (String.toFloat ms)) |> Task.map (\_ -> Http.text ms)

        parts ->
            Task.succeed (Http.text (Debug.toString ( parts, request.query )) |> Http.withHeader "X-A" "b\u{000D}\nc")


show : Task String String -> Task x ()
show task =
    Task.attempt task |> Task.andThen (\r -> Console.print (Debug.toString r))


client : Int -> Task String ()
client port_ =
    show (ask port_ (get "/a%20b//c?d=e") |> Task.map (String.replace "\u{000D}" ""))
        |> then_ (show (ask port_ "POST /echo HTTP/1.1\u{000D}\nHost: x\u{000D}\nTransfer-Encoding: chunked\u{000D}\nConnection: close\u{000D}\n\u{000D}\n3;x\u{000D}\nabc\u{000D}\n0A\u{000D}\n0123456789\u{000D}\n0\u{000D}\nT: u\u{000D}\n\u{000D}\n" |> Task.map last))
        |> then_ (show (ask port_ "POST /echo HTTP/1.1\u{000D}\nHost: x\u{000D}\nContent-Length: 3\u{000D}\n\u{000D}\nabcGET / HTTP/1.0\u{000D}\n\u{000D}\n" |> Task.map (String.lines >> List.filter (String.startsWith "HTTP") >> String.join ",")))
        |> then_ (show (ask port_ "nonsense\u{000D}\n\u{000D}\n" |> Task.map last))
        |> then_ (show (Task.concurrent (List.map (\n -> ask port_ (get ("/wait/" ++ String.fromInt (modBy 10 n)))) (List.range 1 300)) |> Task.map (List.map last >> List.filterMap String.toInt >> List.sum >> String.fromInt)))
        |> then_ (show (Tcp.connect { host = "localhost", port_ = 1 } Tcp.errorToString (\_ -> Task.succeed "?")))
        |> then_ (show (Tcp.connect { host = "no-such-host.invalid", port_ = 1 } Tcp.errorToString (\_ -> Task.succeed "?")))
        |> then_ (show (Tcp.listen { host = "localhost", port_ = port_, limit = 1 } (\_ -> Task.succeed ()) |> Task.mapError Tcp.errorToString |> Task.map (\_ -> "?")))
        |> then_ (show (Tcp.connect { host = "localhost", port_ = port_ } Tcp.errorToString (\c -> Stream.first (Stream.timeout 10 Stream.TimedOut c.input) |> Task.mapError Stream.errorToString |> Task.map (\_ -> "?"))))
        |> then_ (show (Task.timeout 50 (ask port_ (get "/slow")) |> Task.map Debug.toString))


main : Task String ()
main =
    let
        port_ =
            Env.arguments |> List.head |> Maybe.andThen String.toInt |> Maybe.withDefault 0
    in
    -- The limit is less than the clients that come at once.
    Task.race (Http.serve { host = "127.0.0.1", port_ = port_, limit = 100 } handler)
        [ Task.sleep 5 |> then_ (client port_) ]
