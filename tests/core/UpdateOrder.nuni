module Main exposing (main)

import Dict


-- Removing an absent key can rebalance the tree. Dict.map visits its
-- root first, so a callback can observe whether update ran that removal.
main : String
main =
    Dict.fromList [ (1,1), (2,2), (3,3), (4,4) ]
        |> Dict.update 0 (always Nothing)
        |> Dict.map (\key _ -> Debug.todo (String.fromInt key))
        |> Dict.size
        |> String.fromInt
