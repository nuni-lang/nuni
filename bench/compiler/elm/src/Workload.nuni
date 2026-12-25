module Workload exposing (digest, source)


source : Int -> String
source count =
    let
        prelude =
            "fun id(x) = x;\nfun choose(x) = if true then x else x;\nfun prev0(n) = [\"start\"];\n"
    in
    String.concat (prelude :: List.map block (List.range 1 count))


block : Int -> String
block index =
    let
        i = String.fromInt index
        previous = String.fromInt (index - 1)
        a = String.fromInt (modBy 97 index)
        b = String.fromInt (modBy 19 index)
    in
    String.concat
        [ "fun pair", i, "(x) = [x, choose(x)];\n"
        , "fun prev", i, "(n) =\n"
        , "  let copy = id in\n"
        , "  let label = copy(\"row\" ++ \"", i, "\") in\n"
        , "  let base = copy(", a, " + 2 * ", b, ") in\n"
        , "  let values = base :: pair", i, "(n) in\n"
        , "  if n < 1 then label :: prev", previous, "(0) else prev", i, "(n - 1);\n"
        ]


digest : String -> String
digest code =
    let
        step c ( hash, count ) =
            ( modBy 1000000007 (hash * 31 + Char.toCode c), count + 1 )

        ( checksum, length ) =
            String.foldl step ( 0, 0 ) code
    in
    String.fromInt checksum ++ " " ++ String.fromInt length
