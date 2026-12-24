-- elmx-test: types.record.unify
-- expect: reject types
-- expect-region: 15:7-15:41
module Main exposing (..)

-- Shared fields unify in name order (`alpha`, `mid`, `zeta`), never in the order symbols were
-- numbered (`zeta` is met first here): `x` becomes `Int`, so does `y` through `mid`, and the
-- error is at `zeta`; `r : number -> a` (`String -> a` in symbol order). The determinism test
-- (I12) checks this under several interner seeds.


f : { zeta : x, mid : x, alpha : x } -> ()
f _ =
    ()


r y =
    f { alpha = 1, mid = y, zeta = "s" }
