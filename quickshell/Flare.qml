import Quickshell

// blur shape of a concave corner: a square with a quarter circle cut out,
// the circle centred on the square's right and/or bottom side as set
Region {
    id: root

    property int size: 0
    property bool centreRight: false
    property bool centreBottom: false

    width: size
    height: size

    Region {
        shape: RegionShape.Ellipse
        intersection: Intersection.Subtract
        x: root.x - (root.centreRight ? 0 : root.size)
        y: root.y - (root.centreBottom ? 0 : root.size)
        width: 2 * root.size
        height: 2 * root.size
    }
}
