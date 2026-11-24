-- nuni-test: names.operator.chain
-- expect: accept
-- expect-resolved: x = elm/core:Basics.append ; elm/core:Basics.append(_,elm/core:Basics.append(_,_))
-- expect-resolved: y = elm/core:Basics.apR ; elm/core:Basics.apR(elm/core:Basics.apR(_,_),_)
module Main exposing (..)


x a b c =
    a ++ b ++ c


y a f g =
    a |> f |> g
