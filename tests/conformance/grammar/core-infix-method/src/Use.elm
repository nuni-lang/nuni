-- expect: accept
module Use exposing (twice)

import Ops exposing ((|+|), Similar)


twice x =
    x |+| x
