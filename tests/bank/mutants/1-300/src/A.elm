-- expect: accept
module A exposing (a1, a2, common, T(..))


type T
    = T1
    | T2


a1 : Int
a1 =
    0


a2 : Int
a2 =
    1


common : Int
common =
    2


hidden : Int
hidden =
    3
