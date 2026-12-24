-- elmx-test: types.operator, types.import
-- expect: accept
-- expect-type: w : number0 -> number0
-- expect-type: x : number0
-- expect-type: y : elm/core:String.String
-- expect-type: z : elm/core:List.List number0
-- expect-resolved: w = elm/core:Basics.add ; elm/core:Basics.add(_)
-- expect-resolved: x = elm/core:Basics.add,elm/core:Basics.mul ; elm/core:Basics.add(_,elm/core:Basics.mul(_,_))
-- expect-resolved: y = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: z = elm/core:List.cons ; elm/core:List.cons(_,_)
module Main exposing (..)


x =
    1 + 2 * 3


y =
    "a" ++ "b"


z =
    1 :: [ 2 ]


w =
    (+) 1
