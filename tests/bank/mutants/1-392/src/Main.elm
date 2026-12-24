-- expect: reject syntax
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    case Nothing of
        Just x4 ->
            [ (56 + 58), (String.length x4) ]

        Nothing ->
            let
                l5 =
                    True
            in
            []


v8 : List Int -> Maybe String -> U
v8 p6 p7 =
    if False then
        (B ({ a = 31, b = "s39" }).b)

    else
        case (Just "s77") of
            Just x9 ->
                (B ({ a = 20, b = x9 }).b)

            Nothing 
  ->
                C


v11 : Maybe String -> List Int
v11 p10 =
    case (B ("s51" ++ "s26")) of
        A n12 ->
            if (n12 < 95) then
                []

            else
                (v3 { a = 20, b = "s89" } { a = n12, b = "s87" })

        B s13 ->
            [ (29 + 46), 11 ]

        C ->
            let
                l14 =
                    { a = (14 + 21), b = ({ a = 60, b = "s51" }).b }
            in
            [ (List.length []), 20 ]


v15 =
    case (Just ("s47" ++ "s24")) of
        Just x16 ->
            []

        Nothing ->
            if True then
                []

            else
                (v3 { a = 83, b = "s85" } { a = 55, b = "s5" })


v18 : Bool -> List Int
v18 p17 =
    if (not (not True)) then
        (List.map (\e19 -> e19) (v11 Nothing))

    else
        (List.map (\e20 -> (95 + 53)) v15)
