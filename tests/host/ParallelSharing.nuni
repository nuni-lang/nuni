module Main exposing (main)

import Console
import Dict
import Task exposing (Task)


names : List String
names =
    List.map (String.repeat 40) [ "one", "two", "three" ]


type alias Row =
    { key : Int, text : String, data : List Int }


share : List Int -> Row -> ( Row, Row )
share common row =
    let
        fresh =
            { row | data = List.push row.key common }
    in
    ( fresh, fresh )


change : Row -> Row
change row =
    { row | key = row.key + 1, data = List.set 0 row.key row.data }


summary : Row -> ( Int, Int, String )
summary row =
    ( row.key, List.sum row.data, String.left 4 row.text ++ String.right 2 row.text )


run : Int -> String
run n =
    let
        common =
            List.range 1 n

        source =
            String.repeat 50000 "abcé"

        -- A piece smaller than a quarter of its source would be copied.
        make i =
            Row i (String.slice i (i + 80000) source) common

        rows =
            List.map make common

        tail =
            List.drop 3 rows

        same =
            List.parallelMap identity tail

        pieces =
            List.parallelMap .text tail

        -- Both the closure and every row reach common.
        pairs =
            List.parallelMap (share common) tail

        changed =
            List.map (\( a, b ) -> ( summary (change a), summary b )) pairs

        index =
            Dict.fromList (List.map (\r -> ( r.key, r )) rows)

        edits =
            List.parallelMap (\i -> Dict.insert i (make (i + n)) index) common

        read i d =
            Dict.get i d |> Maybe.map .key |> Maybe.withDefault -1

        addName i =
            List.get (modBy 3 i) names |> Maybe.withDefault ""

        slices =
            List.parallelMap (\r -> \i -> String.slice i (i + 3) r.text) tail
    in
    String.join "\n"
        [ Debug.toString (List.map summary (List.take 3 same))
        , Debug.toString (List.take 4 (List.parallelMap (String.right 3) pieces))
        , Debug.toString (List.take 3 changed)
        , Debug.toString ( List.map2 read common edits |> List.sum, List.map (\i -> read i index) common |> List.sum )
        , String.join " " (List.parallelMap addName (List.take 9 common) |> List.map (String.left 5))
        , Debug.toString (List.take 4 (List.map (\f -> f 3) slices))
        , Debug.toString (List.parallelMap change tail |> List.map change |> List.map (.data >> List.sum) |> List.sum)
        , Debug.toString (List.parallelMap .data tail |> List.map (List.set 1 0) |> List.map List.sum |> List.sum)
        , Debug.toString ( List.map (.data >> List.sum) rows |> List.sum, List.sum common )
        ]


main : Task String ()
main =
    Task.defer (\_ -> Console.print (run 64))
