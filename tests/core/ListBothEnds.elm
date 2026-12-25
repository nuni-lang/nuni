module Main exposing (main)

-- A list added to at both ends, in every order, and a list in a record replaced as the list of
-- records is walked.


both : Int -> List a -> a -> List a
both n xs x =
    if n <= 0 then
        xs

    else
        both (n - 1) (List.push x (x :: xs)) x


mixed : Int -> List Int -> List Int
mixed n xs =
    if n <= 0 then
        xs

    else
        case ( modBy 5 n, xs ) of
            ( 0, _ :: rest ) ->
                mixed (n - 1) rest

            ( 1, _ ) ->
                mixed (n - 1) (List.push n (List.push -n xs))

            ( 2, _ ) ->
                mixed (n - 1) (xs ++ [ n, n ])

            _ ->
                mixed (n - 1) (n :: xs)


type alias Item =
    { name : String, sizes : List Int }


measure : List Int -> List Item -> List Item
measure ks items =
    case items of
        [] ->
            []

        item :: rest ->
            { item | sizes = List.map (\k -> k + String.length item.name) ks } :: measure ks rest


main : String
main =
    let
        items =
            measure [ 1, 2 ] (List.reverse (List.map (\i -> { name = String.fromInt i, sizes = [ i ] }) (List.range 8 11)))
    in
    Debug.toString
        ( ( List.sum (both 400 [] 3), List.length (both 400 [ "a" ] "b"), both 3 [ 0 ] 1 )
        , ( List.foldl (\x a -> modBy 4003 (a * 7 + x)) 0 (mixed 400 []), mixed 20 [] )
        , ( items, List.reverse items )
        )
