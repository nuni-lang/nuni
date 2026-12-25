module Main exposing (main)

import Bitwise


ints : List Int -> String
ints ns =
    String.join " " (List.map String.fromInt ns)


main : String
main =
    let
        smallest =
            2 ^ 63

        largest =
            smallest - 1
    in
    String.join "\n"
        [ ints [ largest + 1, negate smallest, abs smallest, smallest // -1, 2 ^ 64, 3 ^ -2 ]
        , ints [ -7 // 2, 7 // -2, 4 // 0, modBy 4 -7, modBy -4 7, modBy 0 -7, remainderBy 4 -7, remainderBy -4 7, remainderBy 0 7 ]
        , ints [ round -2.5, round 2.5, floor -2.1, ceiling -2.1, truncate -2.9, round (0 / 0), truncate (1 / 0), floor (-1 / 0) ]
        , ints
            [ Bitwise.and -1 4294967295
            , Bitwise.or 4294967296 3
            , Bitwise.xor smallest -1
            , Bitwise.complement smallest
            ]
        , ints
            [ Bitwise.shiftLeftBy -1 1
            , Bitwise.shiftLeftBy 40 1
            , Bitwise.shiftRightBy 33 2147483648
            , Bitwise.shiftRightBy 63 smallest
            , Bitwise.shiftRightZfBy 0 -1
            , Bitwise.shiftRightZfBy 1 -1
            , Bitwise.shiftRightZfBy 64 smallest
            ]
        , ints (List.map round [ 4 ^ 0.5, sqrt 64, logBase 2 8, cos pi, sin (degrees 90), tan 0, acos -1, asin 1, atan 1, atan2 1 0, e ])
        , if isInfinite (1 / 0) && isNaN (0 / 0) && (0 / 0 /= 0 / 0) then "ok" else "bad"
        ]
