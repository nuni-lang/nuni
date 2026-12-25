-- elmx-test: eval.class
module Main exposing (main)


class Container f where
    cmap : (a -> b) -> f a -> f b

    wrap : a -> f a


type Box a
    = Box a


instance Container Box where
    cmap g (Box x) =
        Box (g x)

    wrap x =
        Box x


instance Container (Result e) where
    cmap g r =
        case r of
            Ok x ->
                Ok (g x)

            Err e ->
                Err e

    wrap x =
        Ok x


double : Container f => f Int -> f Int
double =
    cmap (\x -> x * 2)


unbox : Box a -> a
unbox (Box x) =
    x


orZero : Result String Int -> Int
orZero r =
    case r of
        Ok x ->
            x

        Err _ ->
            0


main =
    String.fromInt (unbox (double (wrap 21)))
        ++ " "
        ++ String.fromInt (orZero (double (wrap 4)))
        ++ " "
        ++ String.fromInt (orZero (double (Err "no")))
