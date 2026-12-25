module Tree.Zipper exposing
    (..)


import Tree exposing (Forest, Tree(..))


type Breadcrumb a
    = Breadcrumb
        { left : Forest a
        , parent : a
        , right : Forest a
        }


type Zipper a
    = Zipper (Tree a) (List (Breadcrumb a))


map predicate (Zipper tree bs) =
    Zipper (Tree.map predicate tree) <| breadcrumbsMap predicate bs


breadcrumbsMap predicate =
    List.map
        (\(Breadcrumb { left, parent, right }) ->
            Breadcrumb
                { left = Tree.forestMap predicate left
                , parent = predicate parent
                , right = Tree.forestMap predicate right
                }
        )


