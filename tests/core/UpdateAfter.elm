module Main exposing (main)

-- Updates that read the rest of a node after going down one side of it (Dict.update does too),
-- of trees held elsewhere and of trees no one else holds.

import Dict exposing (Dict)


type Tree
    = Leaf
    | Node Tree String Int Tree


add : String -> Tree -> ( Tree, Bool )
add key tree =
    case tree of
        Leaf ->
            ( Node Leaf key 1 Leaf, True )

        Node left at n right ->
            if key < at then
                let
                    ( newLeft, isNew ) =
                        add key left
                in
                ( Node newLeft at n right, isNew )

            else if key > at then
                let
                    ( newRight, isNew ) =
                        add key right
                in
                ( Node left at n newRight, isNew )

            else
                ( Node left at (n + 1) right, False )


toList : Tree -> List ( String, Int )
toList tree =
    case tree of
        Leaf ->
            []

        Node left at n right ->
            toList left ++ (( at, n ) :: toList right)


addAll : List String -> List Tree -> List Tree
addAll keys trees =
    case ( keys, trees ) of
        ( key :: rest, tree :: _ ) ->
            addAll rest (Tuple.first (add key tree) :: trees)

        _ ->
            trees


count : String -> Dict String Int -> Dict String Int
count key =
    Dict.update key (\n -> Just (Maybe.withDefault 0 n + 1))


drop : String -> Dict String Int -> Dict String Int
drop key =
    Dict.update key (Maybe.andThen (\n -> if n > 1 then Just (n - 1) else Nothing))


main : String
main =
    let
        keys =
            List.map (\n -> String.fromInt (modBy 13 (n * 7))) (List.range 1 20)

        alone =
            List.foldl (\key tree -> Tuple.first (add key tree)) Leaf keys

        counts =
            List.foldl count Dict.empty keys

        more =
            List.foldl count counts [ "3", "new", "3" ]

        fewer =
            List.foldl drop counts [ "3", "3", "0", "none" ]
    in
    String.join "\n"
        [ Debug.toString (toList alone)
        , Debug.toString (List.map (toList >> List.map Tuple.second) (addAll (List.take 9 keys) [ Leaf ]))
        , Debug.toString ( counts, more, fewer )
        ]
