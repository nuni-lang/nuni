-- elmx-test: types.termination
module Main exposing (main)


-- Programs whose types do not grow round a cycle of uses: each needs finitely many copies,
-- however deep the types it starts from.


type Cube a
    = Cube (List (List (List a)))


type Rose a
    = Rose a (List (Rose a))


class Size a where
    size : a -> Int


instance Size Int where
    size _ =
        1


instance Size a => Size (List a) where
    size xs =
        sizes xs


instance Size a => Size (Maybe a) where
    size m =
        case m of
            Just x ->
                1 + size x

            Nothing ->
                0


-- A helper at the instance's own type: the same type round the cycle.
sizes : Size a => List a -> Int
sizes xs =
    case xs of
        [] ->
            0

        x :: rest ->
            size x + sizes rest


-- A rose tree's labels, depth first: recursion at one type through `List`'s instances.
labels : Rose a -> List a
labels (Rose x children) =
    x :: List.concatMap labels children


tree : Rose Int
tree =
    Rose 1 [ Rose 2 [ Rose 3 [] ], Rose 4 [] ]


main : String
main =
    String.join "\n"
        [ Debug.toString (Cube [ [ [ 1, 2 ] ], [] ])
        , Debug.toString (labels tree)
        , String.fromInt (size [ Just [ 1, 2 ], Nothing, Just [] ])
        , Debug.toString [ [ [ [ Just ( 1, "a" ) ] ] ] ]
        ]
