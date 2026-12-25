-- expect: reject types
-- expect-region: 21:18-21:19
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    { p1 | a = (String.length "s55") }


v4 p3 =
    ({ a = p3 }).b


v5 =
    78


v8 p6 p7 =
    v5


v10 p9 =
    (v4 (v8 C []))
