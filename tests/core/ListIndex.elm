module Main exposing (main)


type alias Row =
    { id : Int, name : String, flags : List Int }


row : Int -> Row
row i =
    { id = i, name = String.fromInt i, flags = [ i, i + 1 ] }


-- Retain earlier versions while writing across the join with a long shared tail.
shared : Int -> Bool
shared n =
    let
        original = List.map row (List.range 1 n)
        suffix = List.drop 2 original
        left = row 1 :: row 2 :: suffix
        right = row 0 :: suffix
        updated = List.set 2 (row 70) left
        grown = List.push (row 80) right
    in
    List.map (\i -> List.get i left) [ -1, 0, 1, 2, n - 1, n ]
        == [ Nothing, Just (row 1), Just (row 2), Just (row 3), Just (row n), Nothing ]
        && updated == List.map row ([ 1, 2, 70 ] ++ List.range 4 n)
        && grown == List.map row (0 :: (List.range 3 n ++ [ 80 ]))
        && List.set 0 (row 0) left == row 0 :: List.drop 1 original
        && List.set (n - 1) (row 90) left == List.map row (List.range 1 (n - 1) ++ [ 90 ])
        && List.set -1 (row 91) left == left
        && List.set n (row 92) left == left
        && left == original
        && right == row 0 :: suffix
        && suffix == List.map row (List.range 3 n)
        && original == List.map row (List.range 1 n)


-- Start empty, grow past several capacities, then update a list at a nonzero position.
grow : Int -> List Row -> List Row
grow n xs =
    if n == 0 then
        xs

    else
        grow (n - 1) (List.push (row n) xs)


unique : Int -> Bool
unique n =
    let
        changed =
            grow n []
                |> List.drop 3
                |> List.set 0 (row 50)
                |> List.set (n - 4) (row 60)
                |> List.push (row 70)
    in
    changed == List.map row (50 :: (List.reverse (List.range 2 (n - 4)) ++ [ 60, 70 ]))


main : String
main =
    let
        empty : List Int
        empty = []

        nested = [ [ 1, 2 ], [], [ 3 ] ]
        saved = List.get 0 nested |> Maybe.withDefault []
        replaced = List.set 2 saved nested
    in
    String.join "\n"
        [ Debug.toString (List.get 0 empty, List.set 0 7 empty, List.push 7 empty)
        , Debug.toString (List.get 1 [ "a", "b" ], List.get -1 [ "a" ], List.get 1 [ "a" ])
        , Debug.toString (shared 23, unique 67)
        , Debug.toString (List.push saved replaced, nested)
        , Debug.toString (List.map (\f -> f 4) (List.push ((+) 3) (List.set 0 ((*) 2) [ identity ])))
        ]
