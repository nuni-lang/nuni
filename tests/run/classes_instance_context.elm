-- elmx-test: eval.class
module Main exposing (main)


class Size a where
    size : a -> Int


type Box a
    = Box a
    | Empty


instance Size Box2 where
    size _ =
        2


type Box2
    = Box2


instance Size Int where
    size n =
        n


instance Size a => Size (List a) where
    size xs =
        List.foldl (\x total -> total + size x) 0 xs


instance Size a => Size (Box a) where
    size b =
        case b of
            Box x ->
                1 + size x

            Empty ->
                0


-- A user class has no default for a literal's `number`: an annotation fixes it.
counts : Int -> List Int
counts n =
    List.range 1 n


main =
    String.fromInt (size [ Box (counts 2), Empty, Box [ List.length [ () ] ] ])
        ++ " "
        ++ String.fromInt (size (Box Box2))
        ++ " "
        ++ String.fromInt (size [ [ Box2 ], [] ])
