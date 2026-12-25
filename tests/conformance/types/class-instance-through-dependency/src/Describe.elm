-- expect: accept
module Describe exposing (Describe(..))


class Describe a where
    describe : a -> String
