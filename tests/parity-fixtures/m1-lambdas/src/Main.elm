-- expect: accept
-- expect-type: const : t0 -> t1 -> t0
-- expect-type: g : number0
module Main exposing (..)


const =
    \a b -> a


g =
    const 1 "s"
