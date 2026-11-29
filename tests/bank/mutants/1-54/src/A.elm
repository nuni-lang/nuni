-- expect: accept
-- expect-type: a1 : elm/core:Basics.Int
-- expect-type: a2 : elm/core:Basics.Int
-- expect-type: a3 : elm/core:Basics.Int
-- expect-type: a4 : elm/core:Basics.Int
-- expect-type: a5 : elm/core:Basics.Int
-- expect-type: common : elm/core:Basics.Int
-- expect-type: hidden : elm/core:Basics.Int
-- expect-resolved: a1 = ;
-- expect-resolved: a2 = ;
-- expect-resolved: a3 = ;
-- expect-resolved: a4 = ;
-- expect-resolved: a5 = ;
-- expect-resolved: common = ;
-- expect-resolved: hidden = ;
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
