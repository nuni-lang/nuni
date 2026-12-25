module Main exposing (main)

-- Records as Elm writes them: alias constructors (whole, partial and passed on), accessors,
-- updates, extensible records and record patterns.


type alias User =
    { name : String, age : Int, tags : List String }


type alias Point =
    { y : Int, x : Int }


type alias Named a =
    { a | name : String }


greet : Named a -> String
greet { name } =
    "hi " ++ name


rename : String -> Named a -> Named a
rename new thing =
    { thing | name = new }


birthday : User -> User
birthday user =
    { user | age = user.age + 1, tags = "older" :: user.tags }


sumXY : { a | x : Int, y : Int } -> Int
sumXY p =
    p.x - p.y


apply : (a -> b) -> a -> b
apply f a =
    f a


show : User -> String
show { name, age, tags } =
    name ++ " " ++ String.fromInt age ++ " [" ++ String.join "," tags ++ "]"


main : String
main =
    let
        ana =
            User "ana" 40 [ "a", "b" ]

        named =
            User "bob"

        users =
            List.map2 (\age tag -> named age [ tag ]) [ 1, 2 ] [ "x", "y" ]
    in
    String.join "\n"
        [ show ana
        , show (birthday ana)
        , show ana
        , String.join " " (List.map .name (ana :: users))
        , String.fromInt (List.sum (List.map .age (ana :: users)))
        , greet (rename "zoe" ana)
        , greet { name = "row", other = 1.5 }
        , String.fromInt (sumXY (Point 1 10))
        , String.fromInt (sumXY { x = 5, y = 2, z = "extra" })
        , String.fromInt (apply .x (List.map2 Point [ 7 ] [ 9 ] |> List.head |> Maybe.withDefault (Point 0 0)))
        , if { x = 1, y = 2 } == Point 2 1 then
            "equal"

          else
            "different"
        ]
