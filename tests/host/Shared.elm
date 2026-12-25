module Main exposing (main)

import Bytes exposing (Bytes)
import Console
import Dict exposing (Dict)
import Env
import File
import Http
import Sink exposing (Sink)
import Task exposing (Task)


{-| Top-level values of every shape, which all cores read. -}
names : Dict Int String
names =
    Dict.fromList (List.map (\i -> ( i, String.repeat 3 (String.fromInt i) )) (List.range 0 999))


adders : List (Int -> Int)
adders =
    List.map (\n -> (+) n) (List.range 1 20)


nested : List { name : String, parts : List ( Int, Maybe String ) }
nested =
    List.map (\i -> { name = String.slice 1 40 (String.repeat 60 (String.fromInt i)), parts = List.map (\j -> ( j, Just (String.fromInt (i * j)) )) (List.range 1 9) }) (List.range 1 50)


handle : Sink String Bytes -> Dict String Int -> List (Int -> Int) -> String -> Http.Request -> Task Never Http.Response
handle log local more slice request =
    case Http.segments request of
        [ "all", n ] ->
            let
                k = Maybe.withDefault 0 (String.toInt n)
                text =
                    String.join ","
                        [ Maybe.withDefault "-" (Dict.get k names)
                        , String.fromInt (List.foldl (\f x -> f x) k (adders ++ more))
                        , String.fromInt (List.length (List.filter (\r -> String.contains "7" r.name) (List.drop (modBy 40 k) nested)))
                        , String.fromInt (List.sum (List.map (\r -> List.length (( 0, Nothing ) :: r.parts)) nested))
                        , String.fromInt (Dict.foldl (\_ v s -> v + s) 0 (Dict.insert n k local))
                        , slice
                        ]
            in
            Sink.write (Bytes.fromString "x") log
                |> Task.attempt
                |> Task.map (\_ -> Http.text text)

        [ "file" ] ->
            Task.concurrent [ File.read "shared.log", File.read "/nope" |> Task.onError (\_ -> Task.succeed "none") ]
                |> Task.map (\all -> Http.text (String.fromInt (List.length all)))
                |> Task.onError (\_ -> Task.succeed (Http.status 500))

        [ "print" ] ->
            Console.print "a line of a handler" |> Task.map (\_ -> Http.text "ok")

        _ ->
            Task.sleep 3 |> Task.map (\_ -> Http.status 404)


main : Task String ()
main =
    let
        port_ = Maybe.withDefault 0 (Maybe.andThen String.toInt (List.head Env.arguments))
        local = Dict.fromList (List.map (\i -> ( String.fromInt i, i )) (List.range 1 (port_ // 20)))
        slice = String.slice 5 90 (String.repeat port_ "ab")
    in
    Sink.open (Sink.mapError File.errorToString (File.sink "shared.log"))
        (\log -> Http.serve { host = "127.0.0.1", port_ = port_, limit = 40 } (handle log local (List.map (\n -> (*) n) (List.range 1 3)) slice))
