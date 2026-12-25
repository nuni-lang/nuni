-- expect: accept
module A exposing (Eq(..), Show)


class Eq a where
    eq : a -> a -> Bool


class Show a where
    show : a -> String
