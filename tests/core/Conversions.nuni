module Main exposing (main)


show : (a -> String) -> Maybe a -> String
show render value =
    Maybe.withDefault "_" (Maybe.map render value)


main : String
main =
    String.join "\n"
        [ String.join " " (List.map String.fromFloat [ 0, -0.0, 100, 1 / 3, 1.0e-6, 1.0e-7, 1.0e20, 1.0e21, 5.0e-324, 0 / 0, 1 / 0, -1 / 0 ])
        , String.join " " (List.map (String.toInt >> show String.fromInt) [ "", "+", "-", " 1", "7 ", "+08", "-02", "12.1", "3e2", "0x42", "-9223372036854775808", "9223372036854775807", "9223372036854775808", "-9223372036854775809", "99999999999999999999", "١" ])
        , String.join " " (List.map (String.toFloat >> show String.fromFloat) [ "", "NaN", "inf", "+Infinity", "-Infinity", "1e400", "1.", ".5", "+.5", "-.1E+1", "1e-", " 1", "1\u{00A0}", "1\u{0000}", "0x10", "0X10", "0Xb", "0O77", "0B11", "1_2", "1.5e-1", "0X1000000000000081" ])
        ]
