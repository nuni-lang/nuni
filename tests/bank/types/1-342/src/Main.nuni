-- expect: accept
-- expect-type: v1 : elm/core:Basics.Int
-- expect-type: v6 : elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v8 : t0 -> elm/core:Basics.Int
-- expect-resolved: v1 = app:Main.C,elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v6 = elm/core:Basics.append,elm/core:List.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v8 = app:Main.v1,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Int
v1 =
    case C of
        A n2 ->
            let
                l4 =
                    C
            in
            (String.length ("s38" ++ "s87"))

        B s3 ->
            40

        C ->
            ({ a = 1, b = "s45" }).a


v6 : String -> R
v6 p5 =
    { a = (List.length []), b = (p5 ++ p5) }


v8 p7 =
    (v1 + ({ a = 99, b = "s84" }).a)
