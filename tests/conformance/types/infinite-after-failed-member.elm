-- elmx-test: types.infinite, types.error
-- expect: reject types
-- regress: M4-CP8-R2-B1
-- expect-region: 23:45-23:51
module Main exposing (..)

-- `Just v` against `Just ( "s", v )`: the tuples are linked before their members are
-- compared, `Int` against `String` fails first, and the link would leave `v` a cyclic
-- type no later walk meets (CP8 review round 2). One type error, as in Elm; never a limit.


same : a -> a -> a
same x _ =
    x


int : Int -> Int
int n =
    n


g =
    let
        h =
            case ( int 1, 2 ) of
                ( l, m ) as v ->
                    same (Just ( "s", v )) (Just v)
    in
    0
