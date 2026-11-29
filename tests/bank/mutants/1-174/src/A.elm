-- expect: accept
module A exposing (a1, a2, a3, a4, a5, common, T(..))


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


a5 : Int
a5 =
    4


common : Int
common =
    5


hidden : Int
hidden =
    6
