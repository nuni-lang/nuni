module Main exposing (main)

import Env
import Http
import Stream
import Task exposing (Task)


handle : Http.Request -> Task Never Http.Response
handle request =
    case Http.segments request of
        [] ->
            Task.succeed (Http.text "Hello, World!")

        [ "hello", name ] ->
            Task.succeed (Http.text ("Hello, " ++ name ++ "! " ++ Maybe.withDefault "-" (Http.queryValue "q" request)))

        [ "echo" ] ->
            Http.readBytes 100000000 request
                |> Task.map (Http.bytes "application/octet-stream")
                |> Task.onError Task.succeed

        [ "pass" ] ->
            Task.succeed (Http.stream "application/octet-stream" (Stream.mapError Stream.errorToString request.body))

        [ "sleep", ms ] ->
            Task.sleep (Maybe.withDefault 0 (String.toFloat ms)) |> Task.map (\_ -> Http.text "slept")

        [ "sum", n ] ->
            Task.succeed (Http.text (String.fromInt (List.sum (List.range 1 (Maybe.withDefault 0 (String.toInt n))))))

        _ ->
            Task.succeed (Http.status 404)


main : Task String ()
main =
    Http.serve { host = "127.0.0.1", port_ = Maybe.withDefault 8123 (Maybe.andThen String.toInt (List.head Env.arguments)), limit = 20000 } handle
