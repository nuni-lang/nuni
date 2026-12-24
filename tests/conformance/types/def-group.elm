-- elmx-test: types.def
-- expect: accept
-- expect-type: isEven : number0 -> elm/core:Basics.Bool
-- expect-type: isOdd : number0 -> elm/core:Basics.Bool
-- expect-resolved: isEven = app:Main.isOdd,elm/core:Basics.eq,elm/core:Basics.sub ; elm/core:Basics.eq(_,_) elm/core:Basics.sub(_,_)
-- expect-resolved: isOdd = app:Main.isEven,elm/core:Basics.eq,elm/core:Basics.sub ; elm/core:Basics.eq(_,_) elm/core:Basics.sub(_,_)
module Main exposing (..)


isEven n =
    if n == 0 then
        True

    else
        isOdd (n - 1)


isOdd n =
    if n == 0 then
        False

    else
        isEven (n - 1)
