-- expect: accept
module A exposing (a1, a2, a3, a4, common, T(..))


type T
    = T1
    | T2


a1 : Int
a1 =
    0


a2 : Int
a2 =
    1


a3 : Int
a3 =
    2


a4 : Int
a4 =
    3


common : Int
common =
    4


hidden : Int
hidden =
    5
