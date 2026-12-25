-- elmx-test: grammar.decl.infix
-- expect: accept
-- expect-type: same : elm/core-infix-method:Ops.Num -> elm/core-infix-method:Ops.Num -> elm/core-infix-method:Ops.Num
module Ops exposing ((|+|), Similar(..), Num, same)


infix non 4 (|+|) = similar


class Similar a where
    similar : a -> a -> a


type Num
    = Num


instance Similar Num where
    similar a _ =
        a


same : Num -> Num -> Num
same a b =
    similar a b
