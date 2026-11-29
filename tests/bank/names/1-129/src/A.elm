-- expect: accept
-- expect-type: a1 : elm/core:Basics.Int
-- expect-type: a2 : elm/core:Basics.Int
-- expect-type: a3 : elm/core:Basics.Int
-- expect-type: common : elm/core:Basics.Int
-- expect-type: hidden : elm/core:Basics.Int
-- expect-resolved: a1 = ;
-- expect-resolved: a2 = ;
-- expect-resolved: a3 = ;
-- expect-resolved: common = ;
-- expect-resolved: hidden = ;
module A exposing (a1, a2, a3, common, T(..))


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


common : Int
common =
    3


hidden : Int
hidden =
    4
