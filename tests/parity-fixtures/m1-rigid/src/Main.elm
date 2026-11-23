-- expect: accept
-- expect-type: f : t0 -> t0
-- expect-type: k : t0 -> t1 -> t0
module Main exposing (f, k)


f : a -> a
f x =
    x


k : a -> b -> a
k x _ =
    x
