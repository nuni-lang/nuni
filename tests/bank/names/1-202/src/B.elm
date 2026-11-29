-- expect: accept
-- expect-type: b1 : elm/core:Basics.Int
-- expect-type: b2 : elm/core:Basics.Int
-- expect-type: b3 : elm/core:Basics.Int
-- expect-type: b4 : elm/core:Basics.Int
-- expect-type: b5 : elm/core:Basics.Int
-- expect-type: common : elm/core:Basics.Int
-- expect-type: hidden : elm/core:Basics.Int
-- expect-resolved: b1 = ;
-- expect-resolved: b2 = ;
-- expect-resolved: b3 = ;
-- expect-resolved: b4 = ;
-- expect-resolved: b5 = ;
-- expect-resolved: common = ;
-- expect-resolved: hidden = ;
module B exposing (..)


b1 : Int
b1 =
    0


b2 : Int
b2 =
    1


b3 : Int
b3 =
    2


b4 : Int
b4 =
    3


b5 : Int
b5 =
    4


common : Int
common =
    5


hidden : Int
hidden =
    6
