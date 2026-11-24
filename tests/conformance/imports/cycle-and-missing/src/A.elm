-- nuni-test: imports.cycle
-- expect: project-error
module A exposing (..)

import B
import Missing


x =
    1
