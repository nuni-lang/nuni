module Main exposing (main)


count : Int -> String -> Int
count n s =
    case String.uncons s of
        Nothing ->
            n

        Just (_, tail) ->
            count (n + 1) tail


first : Bool -> Char -> Bool
first result c =
    if c == '🍋' then
        result
    else
        Debug.todo "inspected the suffix"


main : String
main =
    let
        data = String.repeat 20000 "🍋中éa"
        view = String.dropLeft 1000 (String.left 77000 data)
        fromView = String.trim ("  " ++ view ++ "  ")
        split = String.split "!" (view ++ "!" ++ view)
        pick n = if modBy 2 n == 0 then Just (n * n) else Nothing
        xs = List.range 1 100000
        (yes, no) = List.partition (\x -> x <= 2) xs
    in
    String.join "\n"
        [ Debug.toString (String.any (first True) view, String.all (first False) view)
        , Debug.toString (String.any (first True) "", String.all (first False) "")
        , Debug.toString (count 0 view, String.length fromView, split == [view,view])
        , Debug.toString (String.slice -5 -1 view, String.dropRight 75996 view, String.right 3 view)
        , Debug.toString (String.map (always '𐐀') "xé字🤖", String.filter ((/=) 'é') "xé字🤖")
        , Debug.toString (String.foldl (\_ n -> n + 1) 0 view, String.foldr (\_ n -> n + 1) 0 view)
        , Debug.toString (List.filterMap pick (List.range 1 5), List.intersperse 0 [1,2,3])
        , Debug.toString (List.concat [[],[1,2],[],[3]], List.concatMap (\n -> [n,n]) [1,2,3])
        , Debug.toString (yes, List.take 2 no, List.length no)
        , Debug.toString (List.length (List.filter (always True) xs), List.length (List.filterMap Just xs))
        , Debug.toString (List.length (List.concatMap List.singleton xs), List.length (List.intersperse 0 xs))
        ]
