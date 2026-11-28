-- nuni-test: grammar.module.import
-- expect: reject syntax
-- expect-region: 8:1-8:7
module Main exposing (x)


x =
    1


import Dict
