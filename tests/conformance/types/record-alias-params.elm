-- elmx-test: types.record.alias
-- expect: accept
-- expect-type: b : { count : elm/core:Basics.Int, value : elm/core:String.String }
-- expect-type: c : { count : elm/core:Basics.Int, value : elm/core:Char.Char }
-- expect-resolved: b = app:Main.Box ;
-- expect-resolved: c = app:Main.Box ;
module Main exposing (..)


type alias Box a =
    { value : a, count : Int }


b : Box String
b =
    Box "s" 1


c =
    Box 'c' 2
