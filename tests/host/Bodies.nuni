module Main exposing (main)

{-| Bodies of requests and responses as streams, over real connections: whole, in chunks, too large, left unread, cut
off, and one that ends only when the client goes away.
-}

import Bytes exposing (Bytes)
import Console
import Env
import File
import Http exposing (Request, Response)
import Sink
import Stream exposing (Stream)
import Task exposing (Task)
import Tcp


crlf : String
crlf =
    "\u{000D}\n"


handler : Request -> Task Never Response
handler request =
    case Http.segments request of
        [ "json" ] ->
            order request |> Task.map (\n -> Http.text ("ordered " ++ String.fromInt n)) |> Task.onError Task.succeed

        [ "text" ] ->
            Http.readText 10 request |> Task.map Http.text |> Task.onError Task.succeed

        [ "lines" ] ->
            Stream.lines request.body
                |> Stream.fold (\line n -> n + String.length line) 0
                |> Task.map (String.fromInt >> Http.text)
                |> Task.onError (\x -> Console.print ("handler: " ++ Stream.errorToString x) |> Task.map (\_ -> Http.status 400))

        [ "unread" ] ->
            Task.succeed (Http.text "no need")

        [ "part" ] ->
            Stream.first request.body
                |> Task.map (\_ -> Http.text "enough")
                |> Task.onError (\_ -> Task.succeed (Http.status 400))

        [ "cancel" ] ->
            Task.timeout 20 (Stream.collect request.body)
                |> Task.map (\_ -> Http.text "stopped")
                |> Task.onError (\_ -> Task.succeed (Http.status 400))

        [ "twice" ] ->
            Task.sequence (List.repeat 2 (Http.readText 10 request))
                |> Task.map (String.join "/" >> Http.text)
                |> Task.onError Task.succeed

        [ "both" ] ->
            Task.concurrent (List.repeat 2 (Http.readText 10 request))
                |> Task.map (List.sort >> String.join "/" >> Http.text)
                |> Task.onError Task.succeed

        [ "framing" ] ->
            Http.text "ok"
                |> Http.withHeader "content-length" "1"
                |> Http.withHeader "Transfer-Encoding" "chunked"
                |> Task.succeed

        [ "quietLength" ] ->
            Stream.bracket (Console.print "opened") (\_ -> Console.print "closed") (\_ -> Stream.every 1.0e9)
                |> Stream.map (\_ -> Bytes.empty)
                |> Http.stream "text/plain"
                |> Http.withHeader "Content-Length" "6"
                |> Task.succeed

        [ "pass" ] ->
            Task.succeed (Http.stream "text/plain" (Stream.mapError Stream.errorToString request.body))

        [ "numbers", n ] ->
            Task.succeed (Http.stream "text/plain" (numbers (Maybe.withDefault 0 (String.toInt n))))

        [ "fails" ] ->
            Task.succeed (Http.stream "text/plain" (Stream.append (numbers 2) (Stream.fromTask (Task.fail "it broke"))))

        [ "events" ] ->
            Stream.fromList [ { name = "", data = "one\ntwo" }, { name = "x\ny", data = "" } ] |> Http.events |> Task.succeed

        [ "endless" ] ->
            Stream.bracket (Console.print "opened") (\_ -> Console.print "closed") (\_ -> Stream.every 5)
                |> Stream.map (\n -> { name = "tick", data = String.fromInt n })
                |> Http.events
                |> Task.succeed

        [ "quiet" ] ->
            Stream.bracket (Console.print "opened") (\_ -> Console.print "closed") (\_ -> Stream.every 1.0e9)
                |> Stream.map (\_ -> { name = "", data = "" })
                |> Http.events
                |> Task.succeed

        [ "file" ] ->
            Http.file "text/plain" "bodies.txt" |> Task.onError (\_ -> Task.succeed (Http.status 404))

        [ "short" ] ->
            Task.succeed (Http.stream "text/plain" (numbers 2) |> Http.withHeader "Content-Length" "100")

        [ "long" ] ->
            Task.succeed (Http.stream "text/plain" (numbers 9) |> Http.withHeader "Content-Length" "3")

        _ ->
            Task.succeed (Http.status 404)


order : Request -> Task Response Int
order request =
    let
        ordered : { amount : Int } -> Int
        ordered { amount } =
            amount + 1
    in
    Http.readJson 40 request |> Task.map ordered


numbers : Int -> Stream x Bytes
numbers n =
    Stream.take n (Stream.every 1) |> Stream.map (\i -> Bytes.fromString (String.fromInt i ++ ";"))


{-| What comes back for some bytes sent, each part after the one before it has had time to arrive.
-}
ask : Int -> List String -> Task String String
ask port_ parts =
    Tcp.connect { host = "127.0.0.1", port_ = port_ }
        Tcp.errorToString
        (\c ->
            Stream.fromList parts
                |> Stream.mapTask 1 (\part -> Task.map (\_ -> Bytes.fromString part) (Task.sleep 5))
                |> Stream.into c.output
                |> Task.onError (\_ -> Task.succeed ())
                |> Task.andThen (\_ -> Stream.collect c.input)
                |> Task.mapError Stream.errorToString
                |> Task.map (Bytes.toStringLossy >> String.replace crlf "|")
        )


show : String -> Task String String -> Task x ()
show name task =
    Task.attempt task
        |> Task.andThen
            (\result ->
                case result of
                    Ok text ->
                        Console.print (name ++ ": " ++ text)

                    Err error ->
                        Console.print (name ++ " fails: " ++ error)
            )


post : String -> List String -> String
post path headers =
    "POST /" ++ path ++ " HTTP/1.1" ++ crlf ++ String.join crlf ("Host: x" :: headers) ++ crlf ++ crlf


bye : String
bye =
    get "none"


get : String -> String
get path =
    "GET /" ++ path ++ " HTTP/1.1" ++ crlf ++ "Host: x" ++ crlf ++ "Connection: close" ++ crlf ++ crlf


chunked : String
chunked =
    "Transfer-Encoding: chunked"


{-| Sends a request, waits for some of the answer and goes away.
-}
leave : Int -> String -> Float -> Task String String
leave port_ path ms =
    Tcp.connect { host = "127.0.0.1", port_ = port_ }
        Tcp.errorToString
        (\c ->
            Sink.write (Bytes.fromString (if path == "posted" then post "quiet" [ "Content-Length: 6" ] else get path)) c.output
                |> Task.andThen (\_ -> Stream.first c.input)
                |> Task.andThen (\_ -> Task.sleep ms)
                |> Task.mapError Stream.errorToString
        )
        |> Task.andThen (\_ -> Task.sleep 50)
        |> Task.map (\_ -> "gone")


client : Int -> Task String ()
client port_ =
    let
        a name parts =
            show name (ask port_ parts)
    in
    Task.map (\_ -> ())
        (Task.sequence
            [ a "json" [ post "json" [ "Content-Length: 13" ] ++ "{\"amount\": 4}" ++ bye ]
            , a "json in parts" [ post "json" [ "Content-Length: 13" ], "{\"amo", "unt\": 4}" ++ bye ]
            , a "json wrong" [ post "json" [ "Content-Length: 2" ] ++ "[]" ++ bye ]
            , a "declared too long" [ post "json" [ "Content-Length: 41" ] ++ String.repeat 41 "x" ++ bye ]
            , a "turns out too long" [ post "json" [ chunked ] ++ "29" ++ crlf ++ String.repeat 41 "x" ++ crlf ++ "0" ++ crlf ++ crlf ++ bye ]
            , a "not text" [ post "text" [ "Content-Length: 1" ], "é" ++ bye ]
            , a "chunks" [ post "lines" [ chunked ] ++ "3" ++ crlf ++ "abc" ++ crlf ++ "4;x=y" ++ crlf ++ "\nde\n" ++ crlf ++ "0" ++ crlf ++ "T: u" ++ crlf ++ crlf ++ bye ]
            , a "chunks cut" [ post "lines" [ chunked ] ++ "0", "3" ++ crlf ++ "a", "bc\u{000D}", "\n4" ++ crlf ++ "\nde\n" ++ crlf ++ "0" ++ "\u{000D}", "\n" ++ crlf ++ bye ]
            , a "no chunk" [ post "lines" [ chunked ] ++ "zz" ++ crlf ++ "abc" ]
            , a "chunk too long" [ post "lines" [ chunked ] ++ "3" ++ crlf ++ "abcd" ++ crlf ++ "0" ++ crlf ++ crlf ]
            , a "unread" [ post "unread" [ "Content-Length: 20000" ], String.repeat 20000 "x" ++ bye ]
            , a "unread chunks" [ post "unread" [ chunked ], "3" ++ crlf ++ "abc" ++ crlf ++ "0" ++ crlf ++ crlf ++ bye ]
            , a "part" [ post "part" [ "Content-Length: 20000" ], String.repeat 10000 "x", String.repeat 10000 "x" ++ bye ]
            , show "cancel" (Task.timeout 500 (ask port_ [ post "cancel" [ chunked ] ++ "1" ]) |> Task.map (Maybe.withDefault "timed out"))
            , a "part chunk" [ post "part" [ chunked ] ++ "6" ++ crlf ++ "abc", "def" ++ crlf ++ "0" ++ crlf ++ crlf ++ bye ]
            , a "twice" [ post "twice" [ "Content-Length: 2" ] ++ "ok" ++ bye ]
            , a "both" [ post "both" [ "Content-Length: 2" ] ++ "ok" ++ bye ]
            , a "both waiting" [ post "both" [ "Content-Length: 2" ], "ok" ++ bye ]
            , a "framing" [ get "framing" ]
            , a "unread and long" [ post "unread" [ "Content-Length: 900000" ], String.repeat 900000 "x" ++ bye ]
            , a "continue" [ post "text" [ "Content-Length: 2", "Expect: 100-continue" ], "ok" ++ bye ]
            , a "no continue" [ post "unread" [ "Content-Length: 2", "Expect: 100-continue" ] ]
            , a "pass" [ post "pass" [ "Content-Length: 6" ], "abc", "def" ++ bye ]
            , a "pass when asked" [ post "pass" [ "Content-Length: 6", "Expect: 100-continue" ], "abc", "def" ++ bye ]
            , a "chunks when asked" [ post "lines" [ chunked, "Expect: 100-continue" ], "3" ++ crlf ++ "abc" ++ crlf ++ "0" ++ crlf ++ crlf ++ bye ]
            , a "numbers" [ get "numbers/12" ]
            , a "none" [ get "numbers/0" ]
            , a "head" [ "HEAD /numbers/3 HTTP/1.1" ++ crlf ++ "Host: x" ++ crlf ++ crlf ++ bye ]
            , a "old client" [ "GET /numbers/3 HTTP/1.0" ++ crlf ++ "Connection: keep-alive" ++ crlf ++ crlf ]
            , a "fails" [ get "fails" ]
            , a "events" [ get "events" ]
            , a "file" [ get "file" ]
            , a "short" [ get "short" ]
            , a "long" [ get "long" ]
            , show "endless" (leave port_ "endless" 20)
            , show "posted" (leave port_ "posted" 0)
            , show "quietLength" (leave port_ "quietLength" 0)
            , show "quiet" (leave port_ "quiet" 0)
            ]
        )


main : Task String ()
main =
    let
        port_ =
            Env.arguments |> List.head |> Maybe.andThen String.toInt |> Maybe.withDefault 0
    in
    File.write "bodies.txt" "some text\n"
        |> Task.mapError File.errorToString
        |> Task.andThen
            (\_ ->
                Task.race (Http.serve { host = "127.0.0.1", port_ = port_, limit = 100 } handler)
                    [ Task.sleep 5 |> Task.andThen (\_ -> client port_) ]
            )
