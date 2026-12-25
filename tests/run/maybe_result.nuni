module Main exposing (main)


safeDiv : Int -> Int -> Maybe Int
safeDiv a b =
    if b == 0 then
        Nothing

    else
        Just (a // b)


parse : String -> Result String Int
parse s =
    case s of
        "one" ->
            Ok 1

        "two" ->
            Ok 2

        _ ->
            Err ("bad: " ++ s)


showMaybe : Maybe Int -> String
showMaybe m =
    case m of
        Just n ->
            "Just " ++ String.fromInt n

        Nothing ->
            "Nothing"


showResult : Result String Int -> String
showResult r =
    case r of
        Ok n ->
            "Ok " ++ String.fromInt n

        Err e ->
            "Err " ++ e


main : String
main =
    showMaybe (safeDiv 7 2)
        ++ ", "
        ++ showMaybe (safeDiv 1 0)
        ++ ", "
        ++ String.fromInt (Maybe.withDefault -1 (safeDiv 1 0))
        ++ ", "
        ++ showMaybe (Maybe.map (\n -> n * 10) (safeDiv 9 3))
        ++ ", "
        ++ showMaybe (Maybe.andThen (safeDiv 100) (Just 5))
        ++ ", "
        ++ showResult (parse "two")
        ++ ", "
        ++ showResult (parse "three")
        ++ ", "
        ++ showResult (Result.map ((+) 1) (parse "one"))
        ++ ", "
        ++ showResult
            (Result.andThen
                (\n ->
                    if n > 1 then
                        Err "big"

                    else
                        Ok n
                )
                (parse "two")
            )
        ++ ", "
        ++ showMaybe (Result.toMaybe (parse "x"))
