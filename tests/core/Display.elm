module Main exposing (main)

import Dict
import Set


type Tree = Empty | Node Int Tree Tree


main : String
main =
    String.join "\n"
        [ Debug.toString (Just 3)
        , Debug.toString [ (LT, EQ, GT), (EQ, compare 1 2, LT) ]
        , Debug.toString { z = Just [ True, False ], a = "hi", b = () }
        , Debug.toString (Node 2 (Node 1 Empty Empty) Empty)
        , Debug.toString (Dict.fromList [ (3, Just 'a'), (1, Nothing) ])
        , Debug.toString (Set.fromList [ 2, 3, 2, 1 ])
        , Debug.toString ([], {}, Nothing)
        , Debug.toString (List.map String.toInt [ "3", "x" ])
        , Debug.toString (Dict.empty, Set.empty)
        , Debug.toString (Just Dict.empty, Just (Set.singleton 1), Just (List.push 3 (List.set 0 3 [ 1 ])))
        , Debug.toString (Debug.log "record" { x = Just 3 })
        , Debug.toString (Err (Just "no"))
        , Debug.toString (String.length (Debug.toString (List.repeat 10000 3)))
        ]
