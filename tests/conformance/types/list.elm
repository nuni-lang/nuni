-- elmx-test: types.list
-- expect: accept
-- expect-type: xs : elm/core:List.List number0
-- expect-type: ys : elm/core:List.List elm/core:String.String
-- expect-type: zs : elm/core:List.List t0
-- expect-resolved: xs = ;
-- expect-resolved: ys = ;
-- expect-resolved: zs = ;
module Main exposing (..)


xs =
    [ 1, 2 ]


ys : List String
ys =
    [ "a" ]


zs =
    []
