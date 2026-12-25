module Main exposing (main)

-- `map` and `filter` write into the list they read when no one else holds it. Each case here
-- makes that possible, or just impossible, and then looks at every list that is left.


type alias Item =
    { name : String, n : Int }


item : Int -> Item
item i =
    { name = String.fromInt (i * 7), n = i }


items : Int -> List Item
items n =
    List.map item (List.range 1 n)


-- A list with one holder, not fused with what reads it.
fresh : Int -> List Item
fresh n =
    List.reverse (items n)


-- Reads the list twice, so that it is made, not fused with what reads it.
show : List Item -> String
show xs =
    String.fromInt (List.length xs)
        ++ (List.map (\x -> " " ++ x.name ++ ":" ++ String.fromInt x.n) xs |> String.concat)


rename : Item -> Item
rename x =
    { x | name = x.name ++ "!" }


keep : (a -> Bool) -> List a -> List a
keep good xs =
    case xs of
        x :: rest ->
            if good x then
                x :: keep good rest

            else
                keep good rest

        [] ->
            []


-- Stops early: what is left is the end of the list that was read.
upTo : Int -> List Item -> List Item
upTo n xs =
    case xs of
        x :: rest ->
            if x.n > n then
                xs

            else
                rename x :: upTo n rest

        [] ->
            []


-- Goes on with another list.
onto : List Item -> List Item -> List Item
onto end xs =
    case xs of
        x :: rest ->
            rename x :: onto end rest

        [] ->
            end


-- Adds two for one: more than was read.
twice : List Item -> List Item
twice xs =
    case xs of
        x :: rest ->
            x :: rename x :: twice rest

        [] ->
            []


-- Reads two for one.
pairs : List Item -> List Item
pairs xs =
    case xs of
        x :: y :: rest ->
            { name = x.name ++ y.name, n = x.n + y.n } :: pairs rest

        _ ->
            xs


-- Uses the rest of the list for each element, so it is never the only holder.
counted : List Item -> List Item
counted xs =
    case xs of
        x :: rest ->
            { x | n = List.length rest } :: counted rest

        [] ->
            []


-- An element used twice, and its neighbours moved.
shifted : Item -> List Item -> List Item
shifted last xs =
    case xs of
        x :: rest ->
            { name = last.name, n = x.n } :: shifted x rest

        [] ->
            []


times : Int -> (a -> a) -> a -> a
times n f x =
    if n <= 0 then
        x

    else
        times (n - 1) f (f x)


main : String
main =
    let
        shared =
            items 6

        tail =
            List.drop 2 shared

        front =
            item 50 :: item 51 :: tail

        nested =
            List.map items [ 3, 0, 2 ]
    in
    String.join "\n"
        [ show (List.map rename (fresh 5))
        , show (keep (\x -> modBy 2 x.n == 0) (fresh 9))
        , show (keep (\x -> x.n > 9) (fresh 9))
        , show (keep (\x -> x.n < 1) (fresh 1))
        , show (List.map rename shared)
        , show (List.map rename tail)
        , show (keep (\x -> x.n /= 4) front)
        , show (List.map rename (item 60 :: items 3))
        , show (List.map rename (List.drop 3 (fresh 8)))
        , show (upTo 3 (fresh 6))
        , show (upTo 0 (fresh 2))
        , show (upTo 9 (fresh 2))
        , show (upTo 3 shared)
        , show (onto (fresh 2) (fresh 3))
        , show (onto shared (fresh 2))
        , show (onto tail shared)
        , show (onto tail (fresh 4))
        , show (times 2 (List.map rename) (onto tail (fresh 3)))
        , show (keep (\x -> x.n /= 2) (onto (fresh 3) (fresh 3)))
        , show (upTo 9 (onto (fresh 2) (onto tail (fresh 2))))
        , show (twice (fresh 4))
        , show (pairs (fresh 5))
        , show (counted (fresh 4))
        , show (shifted (item 0) (fresh 5))
        , show (shifted (item 0) tail)
        , String.join "|" (List.map (List.map rename >> show) nested)
        , String.join "|" (List.map show (keep (List.isEmpty >> not) nested))
        , show (times 5 (List.map rename) (fresh 3))
        , show (times 3 (keep (\x -> modBy 3 x.n /= 1) >> (::) (item 7)) (fresh 7))
        , String.fromInt (List.sum (times 40 (List.map (\x -> x + 1)) (List.range 1 5000)))
        , String.fromInt (List.length (times 40 (keep (\x -> modBy 97 x /= 3)) (List.range 1 5000)))
        , show shared
        , show tail
        , show front
        , String.join "|" (List.map show nested)
        ]
