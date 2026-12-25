-- elmx-test: eval.class
module Main exposing (main)


class Container f where
    cmap : (a -> b) -> f a -> f b

    wrap : a -> f a


class Container f => Pointed f where
    point : f ()

    twice : a -> f ( a, a )
    twice x =
        cmap (\_ -> ( x, x )) point


type Box a
    = Box a


instance Container Box where
    cmap g (Box x) =
        Box (g x)

    wrap x =
        Box x


instance Pointed Box where
    point =
        Box ()


-- A pair of containers is a container when its parts are.
type Both f a
    = Both (f a) (f a)


instance Container f => Container (Both f) where
    cmap g (Both x y) =
        Both (cmap g x) (cmap g y)

    wrap x =
        Both (wrap x) (wrap x)


instance Pointed f => Pointed (Both f) where
    point =
        Both point point


double : Container f => f Int -> f Int
double =
    cmap (\x -> x * 2)


unbox : Box a -> a
unbox (Box x) =
    x


sum : Both Box Int -> Int
sum (Both x y) =
    unbox x + unbox y


firsts : Both Box ( Int, Int ) -> Int
firsts (Both x y) =
    Tuple.first (unbox x) + Tuple.second (unbox y)


main =
    String.fromInt (sum (double (Both (Box 1) (Box 20))))
        ++ " "
        ++ String.fromInt (sum (double (wrap 5)))
        ++ " "
        ++ String.fromInt (firsts (twice 3))
        ++ " "
        ++ String.fromInt (Tuple.first (unbox (twice 7)))
