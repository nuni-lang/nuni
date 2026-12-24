-- elmx-test: names.operator.chain
-- expect: accept
-- expect-resolved: x = elm/core:Basics.append ; elm/core:Basics.append(_,elm/core:Basics.append(_,_))
-- expect-resolved: y = elm/core:Basics.apR ; elm/core:Basics.apR(elm/core:Basics.apR(_,_),_)
-- expect-type: x : appendable0 -> appendable0 -> appendable0 -> appendable0
-- expect-type: y : t0 -> (t0 -> t1) -> (t1 -> t2) -> t2
module Main exposing (..)


x a b c =
    a ++ b ++ c


y a f g =
    a |> f |> g
