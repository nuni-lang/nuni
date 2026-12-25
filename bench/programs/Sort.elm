module Main exposing (main)

-- Equal scores keep their input order. Weight each id by its sorted position.


type alias Entry =
    { id : Int, score : Int }


entry : Int -> Entry
entry i =
    { id = i, score = modBy 1024 (i * 7919) }


main : String
main =
    List.range 1 262144
        |> List.map entry
        |> List.sortBy .score
        |> List.indexedMap (\index item -> (index + 1) * item.id)
        |> List.sum
        |> String.fromInt
