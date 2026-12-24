module Main exposing (main)


bool : Bool -> String
bool b =
    if b then
        "T"

    else
        "F"


main : String
main =
    bool (not True)
        ++ bool (True && False)
        ++ bool (True || False)
        ++ bool (xor True True)
        ++ bool (xor True False)
        ++ bool (True == True)
        ++ bool (False /= True)
        ++ bool (1 /= 1)
        ++ " "
        ++ (if 3 > 2 && "b" > "a" then
                "both"

            else
                "not"
           )
        ++ " "
        ++ bool (List.any identity [ False, True ])
        ++ bool (List.all not [ False, False ])
