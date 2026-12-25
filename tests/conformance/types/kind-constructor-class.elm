-- elmx-test: types.kind.class, types.kind.instance, types.var-app, types.instance, types.method
-- expect: accept
-- expect-type: double : t0 elm/core:Basics.Int -> t0 elm/core:Basics.Int
-- expect-type: boxed : app:Main.Box elm/core:Basics.Int
-- expect-type: result : elm/core:Result.Result elm/core:String.String elm/core:Basics.Int
module Main exposing (..)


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


boxed =
    double (Box 1)


result : Result String Int
result =
    double (wrap 2)
