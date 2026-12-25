module Main exposing (main)

import Dict
import Set


type Box a = Box a | Missing


main : String
main =
    let
        xs = List.range 1 64
        ys = List.reverse xs
        entries = List.map (\k -> (k, String.fromInt k))
        a = Dict.fromList (entries xs)
        b = Dict.fromList (entries ys)
        c = Dict.insert 64 "" b
        nest value = [ Box { x = Just (Dict.singleton "inner" value) } ]
        s = Set.fromList xs
        t = Set.fromList ys
    in
    List.map Debug.toString
        [ a == b, a /= b, a /= c, nest a == nest b, nest a /= nest c
        , Dict.singleton 1 s == Dict.singleton 1 t, s /= t, [ s ] == [ t ]
        , a == Dict.remove 64 b, Dict.empty /= a, Dict.empty == Dict.empty
        ]
        |> String.join " "
