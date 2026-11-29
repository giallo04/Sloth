# Forma builtin reference

## std::core

### abs

`abs(x: Any) -> Any`

Absolute value of a number or quantity.

- `x`: Any, positional 0, required

```forma
abs(-3mm)
```

### sign

`sign(x: Any) -> Int`

Sign of a number: -1, 0 or 1.

- `x`: Any, positional 0, required

```forma
sign(-2)
```

### min

`min(a: Any, b: Any) -> Any`

Smaller of two values of the same dimension.

- `a`: Any, positional 0, required
- `b`: Any, positional 1, required

```forma
min(2mm, 5mm)
```

### max

`max(a: Any, b: Any) -> Any`

Larger of two values of the same dimension.

- `a`: Any, positional 0, required
- `b`: Any, positional 1, required

```forma
max(2mm, 5mm)
```

### clamp

`clamp(x: Any, lo: Any, hi: Any) -> Any`

Limit a value to the range lo..hi.

- `x`: Any, positional 0, required
- `lo`: Any, positional 1, required
- `hi`: Any, positional 2, required

```forma
clamp(12mm, 0mm, 10mm)
```

### sqrt

`sqrt(x: Any) -> Any`

Square root.

- `x`: Any, positional 0, required

```forma
sqrt(16)
```

### pow

`pow(x: Any, n: Int) -> Any`

Raise x to an integer power n.

- `x`: Any, positional 0, required
- `n`: Int, positional 1, required

```forma
pow(2, 3)
```

### sin

`sin(a: Angle) -> Num`

Sine of an angle (the argument needs `deg` or `rad`).

- `a`: Angle, positional 0, required

```forma
sin(30deg)
```

### cos

`cos(a: Angle) -> Num`

Cosine of an angle (the argument needs `deg` or `rad`).

- `a`: Angle, positional 0, required

```forma
cos(60deg)
```

### tan

`tan(a: Angle) -> Num`

Tangent of an angle (the argument needs `deg` or `rad`).

- `a`: Angle, positional 0, required

```forma
tan(45deg)
```

### asin

`asin(x: Num) -> Angle`

Arc sine; returns an Angle.

- `x`: Num, positional 0, required

```forma
asin(0.5)
```

### acos

`acos(x: Num) -> Angle`

Arc cosine; returns an Angle.

- `x`: Num, positional 0, required

```forma
acos(0.5)
```

### atan

`atan(x: Num) -> Angle`

Arc tangent; returns an Angle.

- `x`: Num, positional 0, required

```forma
atan(1)
```

### atan2

`atan2(y: Any, x: Any) -> Angle`

Angle of the point (x, y) from the +X axis.

- `y`: Any, positional 0, required
- `x`: Any, positional 1, required

```forma
atan2(1mm, 1mm)
```

### floor

`floor(x: Any) -> Int`

Round down to an integer (drops the unit).

- `x`: Any, positional 0, required

```forma
floor(2.5)
```

### ceil

`ceil(x: Any) -> Int`

Round up to an integer (drops the unit).

- `x`: Any, positional 0, required

```forma
ceil(2.5)
```

### round

`round(x: Any) -> Int`

Round to the nearest integer (drops the unit).

- `x`: Any, positional 0, required

```forma
round(2.5)
```

### round_to

`round_to(x: Any, step: Any) -> Any`

Round a value to a multiple of step.

- `x`: Any, positional 0, required
- `step`: Any, positional 1, required

```forma
round_to(12.34mm, 0.1mm)
```

### lerp

`lerp(a: Any, b: Any, t: Num) -> Any`

Linear interpolation between a and b at t in 0..1.

- `a`: Any, positional 0, required
- `b`: Any, positional 1, required
- `t`: Num, positional 2, required

```forma
lerp(0mm, 10mm, 0.5)
```

### range

`range(start: Any, stop?: Any, step?: Any) -> List`

List from start up to (excluding) stop. `range(stop)` and `range(start, stop)` default to start = 0 and step = 1 (unitless values only; with a unit, step is required).

- `start`: Any, positional 0, required
- `stop`: Any, positional 1, default (one arg: stop)
- `step`: Any, positional 2, default 1

```forma
range(5)
```

### linspace

`linspace(start: Any, stop: Any, count: Int) -> List`

List of count evenly spaced values from start to stop (inclusive).

- `start`: Any, positional 0, required
- `stop`: Any, positional 1, required
- `count`: Int, positional 2, required

```forma
linspace(0mm, 10mm, 5)
```

### len

`len(x: Any) -> Int`

Number of elements of a list.

- `x`: Any, positional 0, required

```forma
len([1, 2, 3, 4])
```

### sum

`sum(l: List) -> Any`

Sum of the elements of a list.

- `l`: List, positional 0, required

```forma
sum([1, 2, 3, 4])
```

### reverse

`reverse(l: List) -> List`

List in reverse order.

- `l`: List, positional 0, required

```forma
reverse([1, 2, 3, 4])
```

### slice

`slice(l: List, from: Int, to: Int) -> List`

Sub-list from index from (inclusive) to index to (exclusive). On a solid it cuts a Shape2 section.

- `l`: List, positional 0, required
- `from`: Int, positional 1, required
- `to`: Int, positional 2, required

Overload: `slice(s: Solid, z?: Length; plane?: Frame) -> Shape2`

```forma
slice([1, 2, 3, 4], 1, 3)
```

### rand

`rand(seed: Int, index: Int) -> Num`

Deterministic pseudo-random number in [0, 1) from a seed and an index.

- `seed`: Int, positional 0, required
- `index`: Int, positional 1, required

```forma
rand(1, 0)
```

### str

`str(x: Any) -> Str`

Convert a value to text.

- `x`: Any, positional 0, required

```forma
str(5)
```

### vec2

`vec2(x: Any, y: Any) -> Vec2`

Build a 2D vector.

- `x`: Any, positional 0, required
- `y`: Any, positional 1, required

```forma
vec2(1mm, 2mm)
```

### vec3

`vec3(x: Any, y: Any, z: Any) -> Vec3`

Build a 3D vector.

- `x`: Any, positional 0, required
- `y`: Any, positional 1, required
- `z`: Any, positional 2, required

```forma
vec3(1mm, 2mm, 3mm)
```

### dot

`dot(a: Any, b: Any) -> Any`

Dot product of two vectors.

- `a`: Any, positional 0, required
- `b`: Any, positional 1, required

```forma
dot([1mm, 0mm, 0mm], [0mm, 1mm, 0mm])
```

### cross

`cross(a: Vec3, b: Vec3) -> Vec3`

Cross product of two 3D vectors.

- `a`: Vec3, positional 0, required
- `b`: Vec3, positional 1, required

```forma
cross([1mm, 0mm, 0mm], [0mm, 1mm, 0mm])
```

### norm

`norm(v: Any) -> Any`

Length of a vector.

- `v`: Any, positional 0, required

```forma
norm([3mm, 4mm, 0mm])
```

### normalize

`normalize(v: Any) -> Any`

Unit vector with the same direction (dimensionless).

- `v`: Any, positional 0, required

```forma
normalize([3mm, 4mm, 0mm])
```

### distance

`distance(a: Any, b: Any) -> Any`

Distance between two points.

- `a`: Any, positional 0, required
- `b`: Any, positional 1, required

```forma
distance([0mm, 0mm, 0mm], [3mm, 4mm, 0mm])
```

### angle_between

`angle_between(a: Any, b: Any) -> Angle`

Angle between two vectors.

- `a`: Any, positional 0, required
- `b`: Any, positional 1, required

```forma
angle_between([1mm, 0mm, 0mm], [0mm, 1mm, 0mm])
```

### section

`section(s: Solid, offset: Length; axis?: Str) -> Shape2`

Cross-section of a solid at the plane axis = offset, as a Shape2. 2D coordinates: z gives (x, y), x gives (y, z), y gives (z, x).

- `s`: Solid, positional 0, required
- `offset`: Length, positional 1, required
- `axis`: Str, named only, default "z"

```forma
extrude(section(box(10mm, align: "center"), 0mm), 2mm)
```

## std::enclosure

### box_with_lid

`box_with_lid(inner: Vec3, wall?: Length; lid_t?: Length, lip_h?: Length, screw?: Str, insert?: Bool) -> Record`

Enclosure with lid; returns a record with .base, .lid and .lid_closed.

- `inner`: Vec3, positional 0, required
- `wall`: Length, positional 1, default 2.4mm
- `lid_t`: Length, named only, default wall
- `lip_h`: Length, named only, default 3mm
- `screw`: Str, named only, default "M3"
- `insert`: Bool, named only, default false

```forma
box_with_lid(inner: [60mm, 40mm, 20mm])
```

## std::fasteners

### fastener

`fastener(size: Str) -> Record`

Dimensions of a metric fastener as a record (.d, .tap_d, ...).

- `size`: Str, positional 0, required

```forma
fastener("M3")
```

### screw_hole

`screw_hole(size: Str, depth: Length; clearance?: Str, head?: Str) -> Solid`

Screw clearance hole, optionally with a counterbore or countersink head.

- `size`: Str, positional 0, required
- `depth`: Length, positional 1, required
- `clearance`: Str, named only, default "normal"
- `head`: Str, named only, default "none"

```forma
screw_hole("M3", depth: 5mm)
```

### nut_trap

`nut_trap(size: Str, depth?: Length; fit?: Any, comp?: Bool) -> Solid`

Hexagonal pocket that holds a nut.

- `size`: Str, positional 0, required
- `depth`: Length, positional 1, default nut height + 0.4mm
- `fit`: Any, named only, default 0
- `comp`: Bool, named only, default true

```forma
nut_trap("M3")
```

### heat_insert_hole

`heat_insert_hole(size: Str, depth?: Length; fit?: Any, comp?: Bool) -> Solid`

Hole sized for a heat-set insert.

- `size`: Str, positional 0, required
- `depth`: Length, positional 1, default insert depth + 1mm
- `fit`: Any, named only, default 0
- `comp`: Bool, named only, default true

```forma
heat_insert_hole("M3")
```

## std::features

### hole

`hole(d: Any, depth: Length; fit?: Any, comp?: Bool) -> Solid`

Cylindrical void tool of diameter d and given depth.

- `d`: Any, positional 0, required
- `depth`: Length, positional 1, required
- `fit`: Any, named only, default 0
- `comp`: Bool, named only, default true

```forma
hole(4mm, 10mm)
```

### slot

`slot(w: Any, l: Length, depth: Length; fit?: Any, comp?: Bool) -> Solid`

Oblong void tool of width w and length l.

- `w`: Any, positional 0, required
- `l`: Length, positional 1, required
- `depth`: Length, positional 2, required
- `fit`: Any, named only, default 0
- `comp`: Bool, named only, default true

```forma
slot(4mm, 10mm, 5mm)
```

### pocket

`pocket(size: Any, depth: Length) -> Solid`

Rectangular or profile-shaped void tool of given depth.

- `size`: Any, positional 0, required
- `depth`: Length, positional 1, required

```forma
pocket([10mm, 5mm], 2mm)
```

### counterbore

`counterbore(d: Any, depth: Length, head_d: Length, head_depth: Length; fit?: Any, comp?: Bool) -> Solid`

Hole with a cylindrical recess for a screw head.

- `d`: Any, positional 0, required
- `depth`: Length, positional 1, required
- `head_d`: Length, positional 2, required
- `head_depth`: Length, positional 3, required
- `fit`: Any, named only, default 0
- `comp`: Bool, named only, default true

```forma
counterbore(3mm, 10mm, 6mm, 3mm)
```

### countersink

`countersink(d: Any, depth: Length, head_d: Length, angle?: Angle; fit?: Any, comp?: Bool) -> Solid`

Hole with a conical recess for a flat screw head.

- `d`: Any, positional 0, required
- `depth`: Length, positional 1, required
- `head_d`: Length, positional 2, required
- `angle`: Angle, positional 3, default 90deg
- `fit`: Any, named only, default 0
- `comp`: Bool, named only, default true

```forma
countersink(3mm, 10mm, 6mm)
```

### drill

`drill(target: Solid, at: Any, d: Any, depth?: Any; fit?: Any, comp?: Bool) -> Solid`

Subtract a hole from a target at a frame; the hole goes along -z of the frame.

- `target`: Solid, positional 0, required
- `at`: Any, positional 1, required
- `d`: Any, positional 2, required
- `depth`: Any, positional 3, default "through"
- `fit`: Any, named only, default 0
- `comp`: Bool, named only, default true

```forma
drill(box(20mm), anchor(box(20mm), "top"), 4mm, depth: 5mm)
```

### cut_at

`cut_at(target: Solid, cutter: Solid, at: Any) -> Solid`

Subtract a void cutter from a target at a frame.

- `target`: Solid, positional 0, required
- `cutter`: Solid, positional 1, required
- `at`: Any, positional 2, required

```forma
cut_at(box(20mm), cutter(cylinder(h: 5mm, d: 4mm)), anchor(box(20mm), "top"))
```

### standoff

`standoff(h: Length, d: Length, hole_d?: Length, hole_depth?: Length; fit?: Any) -> Solid`

Cylindrical standoff with an optional screw hole.

- `h`: Length, positional 0, required
- `d`: Length, positional 1, required
- `hole_d`: Length, positional 2, default 0mm
- `hole_depth`: Length, positional 3, default h
- `fit`: Any, named only, default 0

```forma
standoff(8mm, 6mm, hole_d: 3mm)
```

### rib

`rib(length: Length, height: Length, thickness: Length, taper?: Length) -> Solid`

Stiffening rib along X with optional taper.

- `length`: Length, positional 0, required
- `height`: Length, positional 1, required
- `thickness`: Length, positional 2, required
- `taper`: Length, positional 3, default 0mm

```forma
rib(20mm, 10mm, 2mm)
```

### rounded_box

`rounded_box(size: Any, r: Length, align?: Str; segments?: Int) -> Solid`

Box with rounded edges of radius r.

- `size`: Any, positional 0, required
- `r`: Length, positional 1, required
- `align`: Str, positional 2, default "bottom"
- `segments`: Int, named only, default auto

```forma
rounded_box([20mm, 10mm, 5mm], 2mm)
```

### chamfer_box

`chamfer_box(size: Any, c: Length, align?: Str) -> Solid`

Box with chamfered edges of size c.

- `size`: Any, positional 0, required
- `c`: Length, positional 1, required
- `align`: Str, positional 2, default "bottom"

```forma
chamfer_box([20mm, 10mm, 5mm], 1mm)
```

### hollow

`hollow(s: Solid, wall: Length, open?: Str; method?: Str, quality?: Str, cell?: Length) -> Solid`

Hollow out a solid with the given wall; open selects an open face (bbox method, prismatic shapes). method: "offset" gives a uniform wall for any shape (open is not supported); quality or cell set the grid.

- `s`: Solid, positional 0, required
- `wall`: Length, positional 1, required
- `open`: Str, positional 2, default "none"
- `method`: Str, named only, default "bbox"
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

```forma
hollow(box(20mm), 2mm, open: "top")
```

## std::measure

### volume

`volume(s: Solid) -> Volume`

Volume of a solid.

- `s`: Solid, positional 0, required

```forma
volume(box(10mm))
```

### area

`area(s: Solid) -> Area`

Area of a profile or surface area of a solid.

- `s`: Solid, positional 0, required

Overload: `area(s: Shape2) -> Area`

```forma
area(rect([10mm, 10mm]))
```

### mass

`mass(s: Solid) -> Mass`

Mass of a solid from the process density.

- `s`: Solid, positional 0, required

```forma
mass(box(10mm))
```

### center_of_mass

`center_of_mass(s: Solid) -> Vec3`

Center of mass of a solid.

- `s`: Solid, positional 0, required

```forma
center_of_mass(box(10mm))
```

### min_distance

`min_distance(a: Solid, b: Solid) -> Any`

Smallest distance between two solids.

- `a`: Solid, positional 0, required
- `b`: Solid, positional 1, required

```forma
min_distance(box(10mm), move(box(10mm), by: [20mm, 0mm, 0mm]))
```

### overlap_volume

`overlap_volume(a: Solid, b: Solid) -> Any`

Volume shared by two solids.

- `a`: Solid, positional 0, required
- `b`: Solid, positional 1, required

```forma
overlap_volume(box(10mm), move(box(10mm), by: [5mm, 0mm, 0mm]))
```

### no_overlap

`no_overlap(a: Solid, b: Solid) -> Bool`

True when two solids do not intersect.

- `a`: Solid, positional 0, required
- `b`: Solid, positional 1, required

```forma
no_overlap(box(10mm), move(box(10mm), by: [20mm, 0mm, 0mm]))
```

### contains

`contains(outer: Solid, inner: Any) -> Any`

True when the outer solid contains the inner one.

- `outer`: Solid, positional 0, required
- `inner`: Any, positional 1, required

```forma
contains(box(20mm), box(5mm))
```

### component_count

`component_count(s: Solid) -> Int`

Number of disjoint connected components of a solid.

- `s`: Solid, positional 0, required

```forma
component_count(box(10mm))
```

## std::ops

### union

`union(l: ShapeList) -> Any`

Union of a non-empty list of solids or profiles.

- `l`: ShapeList, positional 0, required

```forma
union([box(10mm), move(box(10mm), by: [5mm, 0mm, 0mm])])
```

### intersection

`intersection(l: ShapeList) -> Any`

Intersection of a non-empty list of solids or profiles.

- `l`: ShapeList, positional 0, required

```forma
intersection([box(10mm), move(box(10mm), by: [5mm, 0mm, 0mm])])
```

### hull

`hull(l: List) -> Solid`

Convex hull of a non-empty list of solids.

- `l`: List, positional 0, required

```forma
hull([box(5mm), move(box(5mm), by: [10mm, 0mm, 0mm])])
```

### sweep

`sweep(profile: Shape2, path: Any; twist?: Angle, scale?: Any) -> Solid`

Sweep a 2D profile along a path, optionally twisting and scaling. A closed path gives a ring without end caps: twist must then be a multiple of 360deg and scale 1.

- `profile`: Shape2, positional 0, required
- `path`: Any, positional 1, required
- `twist`: Angle, named only, default 0deg
- `scale`: Any, named only, default 1

```forma
sweep(circle(d: 6mm), spline([[0mm, 0mm, 0mm], [10mm, 0mm, 10mm], [20mm, 0mm, 10mm], [30mm, 0mm, 0mm]], segments: 16))
```

### pipe

`pipe(path: Any, d?: Length; r?: Length, segments?: Int) -> Solid`

Sweep a circle along an open or closed path (d or r).

- `path`: Any, positional 0, required
- `d`: Length, positional 1, default (or r)
- `r`: Length, named only, default (or d)
- `segments`: Int, named only, default auto

```forma
pipe(helix(8mm, 6mm, 3), d: 2mm)
```

### loft

`loft(sections: List, h?: Length; at?: LengthList, interp?: Str, samples?: Int, steps?: Int) -> Solid`

Blend 2D sections along +Z; give the total height h or one level per section with at.

- `sections`: List, positional 0, required
- `h`: Length, positional 1, default (or at)
- `at`: LengthList, named only, default (or h)
- `interp`: Str, named only, default "linear"
- `samples`: Int, named only, default auto
- `steps`: Int, named only, default 8

```forma
loft([circle(d: 40mm), circle(d: 24mm)], h: 30mm)
```

### cutter

`cutter(s: Solid) -> Solid`

Turn a solid into a void tool to be subtracted.

- `s`: Solid, positional 0, required

```forma
cutter(cylinder(h: 5mm, d: 3mm))
```

### move

`move(s: Solid, by: Vec3) -> Any`

Translate a solid (by: Vec3) or a profile (by: Vec2).

- `s`: Solid, positional 0, required
- `by`: Vec3, positional 1, required

Overload: `move(s: Field, by: Vec3) -> Any`

Overload: `move(s: Shape2, by: Vec2) -> Any`

Overload: `move(s: Shape2, by: Vec3) -> Any`

```forma
move(box(10mm), by: [5mm, 0mm, 0mm])
```

### rotate

`rotate(s: Solid, by: Vec3) -> Any`

Rotate a solid by three angles about x, y, z (or a profile by one angle).

- `s`: Solid, positional 0, required
- `by`: Vec3, positional 1, required

Overload: `rotate(s: Field, by: Vec3) -> Any`

Overload: `rotate(s: Shape2, by: Angle) -> Any`

Overload: `rotate(s: Shape2, by: Vec3) -> Any`

```forma
rotate(box(10mm), by: [0deg, 0deg, 45deg])
```

### rotate_about

`rotate_about(s: Solid, angle: Angle, axis: Vec3, pivot?: Vec3) -> Solid`

Rotate a solid by angle about an axis through an optional pivot.

- `s`: Solid, positional 0, required
- `angle`: Angle, positional 1, required
- `axis`: Vec3, positional 2, required
- `pivot`: Vec3, positional 3, default origin

```forma
rotate_about(box(10mm), 45deg, [0, 0, 1])
```

### scale

`scale(s: Solid, by: Any) -> Solid`

Scale a solid or profile by a positive factor or vector.

- `s`: Solid, positional 0, required
- `by`: Any, positional 1, required

Overload: `scale(s: Field, by: Any) -> Any`

```forma
scale(box(10mm), 2)
```

### mirror

`mirror(s: Solid, normal: Vec3; offset?: Length) -> Solid`

Mirror a solid across the plane with the given normal; the plane goes through the origin unless offset (a distance along the normal) is given. Anchors are mirrored too.

- `s`: Solid, positional 0, required
- `normal`: Vec3, positional 1, required
- `offset`: Length, named only, default 0mm

```forma
mirror(box(10mm), [1, 0, 0])
```

### symmetric

`symmetric(s: Solid, axis?: Str; offset?: Length) -> Solid`

Union of a solid with its mirror image across the x, y or z plane (through the origin, or at distance offset along that axis).

- `s`: Solid, positional 0, required
- `axis`: Str, positional 1, default "x"
- `offset`: Length, named only, default 0mm

Overload: `symmetric(s: Field, axis?: Str; offset?: Length) -> Any`

```forma
symmetric(move(box(5mm), by: [10mm, 0mm, 0mm]), axis: "x")
```

### split

`split(s: Solid, offset: Length; axis?: Str, side?: Str) -> Solid`

Keeps one half of a solid, cut by the plane axis = offset: the part above it (side: "above", default) or below it. A plane beyond the kept side returns the solid unchanged; beyond the other side is an error. Anchors are not recomputed.

- `s`: Solid, positional 0, required
- `offset`: Length, positional 1, required
- `axis`: Str, named only, default "z"
- `side`: Str, named only, default "above"

```forma
split(box(10mm, align: "center"), 2mm)
```

### to_frame

`to_frame(s: Solid, at: Frame) -> Solid`

Place a solid into a coordinate frame.

- `s`: Solid, positional 0, required
- `at`: Frame, positional 1, required

```forma
to_frame(box(10mm), anchor(box(10mm), "top"))
```

### bbox

`bbox(s: Solid) -> BBox`

Bounding box with .min, .max, .size and .center.

- `s`: Solid, positional 0, required

```forma
bbox(box(10mm))
```

### anchor

`anchor(s: Solid, name: Str) -> Frame`

Named anchor of a solid as a Frame (face or point, e.g. "top").

- `s`: Solid, positional 0, required
- `name`: Str, positional 1, required

```forma
anchor(box(10mm), "top")
```

### with_anchor

`with_anchor(s: Solid, name: Str, at: Frame) -> Solid`

Add a custom named anchor to a solid.

- `s`: Solid, positional 0, required
- `name`: Str, positional 1, required
- `at`: Frame, positional 2, required

```forma
with_anchor(box(10mm), "tip", frame([0mm, 0mm, 10mm]))
```

### frame

`frame(origin?: Vec3, x?: Vec3, z?: Vec3) -> Frame`

Coordinate frame from an origin and optional x and z directions.

- `origin`: Vec3, positional 0, default origin
- `x`: Vec3, positional 1, default [1,0,0]
- `z`: Vec3, positional 2, default [0,0,1]

```forma
frame([0mm, 0mm, 5mm])
```

### shift

`shift(f: Frame, by: Vec3) -> Frame`

Move a frame by a vector.

- `f`: Frame, positional 0, required
- `by`: Vec3, positional 1, required

```forma
shift(frame([0mm, 0mm, 0mm]), [1mm, 0mm, 0mm])
```

### attach

`attach(child: Solid, to: Frame, from?: Any, offset?: Any, spin?: Angle) -> Solid`

Attach a child solid to a frame of a parent (from selects the child anchor).

- `child`: Solid, positional 0, required
- `to`: Frame, positional 1, required
- `from`: Any, positional 2, default "bottom"
- `offset`: Any, positional 3, default none
- `spin`: Angle, positional 4, default 0deg

```forma
attach(box(5mm), anchor(box(10mm), "top"))
```

### offset

`offset(shape: Shape2, delta: Length, join?: Str) -> Shape2`

Grow or shrink by delta. A 2D profile takes join (miter, bevel or round); a solid behaves like grow (delta > 0) or shrink (delta < 0) and takes quality or cell, no join; a 2D path behaves like offset_path.

- `shape`: Shape2, positional 0, required
- `delta`: Length, positional 1, required
- `join`: Str, positional 2, default "miter"

Overload: `offset(shape: Solid, delta: Length; quality?: Str, cell?: Length) -> Solid`

Overload: `offset(shape: Any, delta: Length) -> Any`

```forma
offset(rect([10mm, 10mm]), 1mm, join: "round")
```

### round2

`round2(shape: Shape2, r: Length) -> Shape2`

Round the corners of a 2D profile with radius r.

- `shape`: Shape2, positional 0, required
- `r`: Length, positional 1, required

```forma
round2(rect([10mm, 10mm]), 2mm)
```

### extrude

`extrude(profile: Shape2, h: Length; twist?: Angle, scale?: Any) -> Solid`

Extrude a profile along +Z by h, optionally with twist and scale.

- `profile`: Shape2, positional 0, required
- `h`: Length, positional 1, required
- `twist`: Angle, named only, default 0deg
- `scale`: Any, named only, default 1

```forma
extrude(rect([10mm, 10mm]), 5mm)
```

### revolve

`revolve(profile: Shape2, angle?: Angle; segments?: Int) -> Solid`

Revolve a profile around the Z axis (default full turn).

- `profile`: Shape2, positional 0, required
- `angle`: Angle, positional 1, default 360deg
- `segments`: Int, named only, default auto

```forma
revolve(polygon([[0mm, 0mm], [5mm, 0mm], [5mm, 10mm], [0mm, 10mm]]))
```

### project

`project(s: Solid, plane?: Frame) -> Shape2`

Shadow of a solid on a plane as a 2D profile.

- `s`: Solid, positional 0, required
- `plane`: Frame, positional 1, default world

```forma
project(box(10mm))
```

### trim

`trim(s: Solid, plane?: Frame, keep?: Str; normal?: Vec3, offset?: Length) -> Solid`

Cut a solid with a plane (a Frame, or a normal with an offset).

- `s`: Solid, positional 0, required
- `plane`: Frame, positional 1, default none
- `keep`: Str, positional 2, default "above"
- `normal`: Vec3, named only, default none
- `offset`: Length, named only, default 0mm

```forma
trim(box(10mm), normal: [0, 0, 1], offset: 5mm)
```

### rgb

`rgb(r: Int, g: Int, b: Int, a?: Int) -> Color`

Color from integer channels 0-255 (alpha `a` defaults to 255).

- `r`: Int, positional 0, required
- `g`: Int, positional 1, required
- `b`: Int, positional 2, required
- `a`: Int, positional 3, default 255

```forma
paint(box(size: 10mm), color: rgb(255, 0, 0))
```

### hex

`hex(s: Str) -> Color`

Color from a "#RRGGBB" or "#RRGGBBAA" string.

- `s`: Str, positional 0, required

```forma
paint(box(size: 10mm), color: hex("#2288CC"))
```

### paint

`paint(s: Any, color: Color) -> Solid`

Colors a solid or a field; the geometry (and the STL) does not change. The last paint wins. On a field, each triangle of field_to_solid takes the color of the dominant leaf (union: smaller distance, subtraction: the tool color on the cut face).

- `s`: Any, positional 0, required
- `color`: Color, positional 1, required

```forma
paint(box(size: 10mm), color: rgb(0, 128, 255))
```

### material

`material(s: Any, color: Color; name?: Str) -> Solid`

Like paint (solid or field); `name` labels the material (not used by the exporters yet).

- `s`: Any, positional 0, required
- `color`: Color, positional 1, required
- `name`: Str, named only, default ""

```forma
material(box(size: 10mm), color: hex("#00FF00"), name: "lid")
```

### oklch

`oklch(l: Num, c: Num, h: Angle, a?: Int) -> Color`

Color from OKLCH: lightness l in 0..=1, chroma c >= 0, hue h as an angle (alpha a defaults to 255). Out-of-gamut colors lose chroma until they fit sRGB.

- `l`: Num, positional 0, required
- `c`: Num, positional 1, required
- `h`: Angle, positional 2, required
- `a`: Int, positional 3, default 255

```forma
paint(box(size: 10mm), color: oklch(0.7, 0.15, 140deg))
```

### mix

`mix(a: Color, b: Color, t: Num; space?: Str) -> Color`

Interpolates two colors (t in 0..=1, rounded to 8 bits). space: srgb (default, per channel) or oklab (perceptual).

- `a`: Color, positional 0, required
- `b`: Color, positional 1, required
- `t`: Num, positional 2, required
- `space`: Str, named only, default "srgb"

```forma
paint(box(size: 10mm), color: mix(rgb(255, 0, 0), rgb(0, 0, 255), 0.5))
```

### palette

`palette(colors: List) -> List`

Checks a non-empty list of colors and returns it; index it with p[i].

- `colors`: List, positional 0, required

```forma
palette([rgb(255, 0, 0), rgb(0, 255, 0)])
```

### edges

`edges(s: Solid; angle?: Angle, dir?: Str, kind?: Str, r?: Length, above?: Length, below?: Length, pos_axis?: Str, within_min?: Vec3, within_max?: Vec3) -> Field`

Selects the sharp edges of a solid (angle between face normals at least `angle`) as a Field of capsules of radius r. Pass it to fillet or chamfer with `edges:`. dir: any, x, y or z keeps edges parallel to an axis; kind: any, convex or concave; within_min/within_max (Vec3, each optional) keep only edges entirely inside that box.

- `s`: Solid, positional 0, required
- `angle`: Angle, named only, default 30deg
- `dir`: Str, named only, default "any"
- `kind`: Str, named only, default "any"
- `r`: Length, named only, default 1mm
- `above`: Length, named only, default (none)
- `below`: Length, named only, default (none)
- `pos_axis`: Str, named only, default "z"
- `within_min`: Vec3, named only, default (none)
- `within_max`: Vec3, named only, default (none)

```forma
field_to_solid(edges(box([10mm, 10mm, 10mm]), dir: "z", r: 1mm), quality: "draft")
```

### faces

`faces(s: Solid; dir?: Str, angle?: Angle, r?: Length) -> Field`

Selects the faces of a solid whose normal is within `angle` of `dir` (x, y, z, -x, -y or -z) as a Field, thickened by r. Combine with union, intersection or `-`.

- `s`: Solid, positional 0, required
- `dir`: Str, named only, default "z"
- `angle`: Angle, named only, default 30deg
- `r`: Length, named only, default 1mm

```forma
field_to_solid(faces(box([10mm, 10mm, 10mm]), dir: "z", r: 1mm), quality: "draft")
```

### chamfer

`chamfer(s: Solid, c: Length; edges?: Field, faces?: Field, quality?: Str, cell?: Length) -> Solid`

Cuts a flat bevel of size c on the convex sharp edges (all edges of at least 30deg, or those given with `edges:`, or lying on the faces given with `faces:`). Computed in the field domain, so corners are approximate.

- `s`: Solid, positional 0, required
- `c`: Length, positional 1, required
- `edges`: Field, named only, default (all)
- `faces`: Field, named only, default (none)
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

```forma
chamfer(box([10mm, 10mm, 10mm]), c: 1mm, quality: "draft")
```

### field_sphere

`field_sphere(d?: Length; r?: Length) -> Field`

Implicit sphere field (SDF); turn it into a solid with field_to_solid. Give d or r (never both).

- `d`: Length, positional 0, default (or r)
- `r`: Length, named only, default (or d)

```forma
field_to_solid(field_sphere(r: 5mm), quality: "draft")
```

### field_box

`field_box(size: Any; round?: Length) -> Field`

Implicit box field (SDF) centered at the origin; round rounds the edges (at most half the smallest side). Move it with move(f, by: Vec3).

- `size`: Any, positional 0, required
- `round`: Length, named only, default 0mm

```forma
field_to_solid(field_box([10mm, 6mm, 4mm], round: 1mm), quality: "draft")
```

### field_cylinder

`field_cylinder(h: Length, d?: Length; r?: Length, axis?: Str) -> Field`

Implicit cylinder field centered at the origin, height h along axis (x|y|z, default z). Give d or r (never both).

- `h`: Length, positional 0, required
- `d`: Length, positional 1, default (or r)
- `r`: Length, named only, default (or d)
- `axis`: Str, named only, default "z"

```forma
field_to_solid(field_cylinder(10mm, r: 3mm, axis: "x"), quality: "draft")
```

### field_torus

`field_torus(major: Length, minor: Length; axis?: Str) -> Field`

Implicit torus field around axis (x|y|z, default z); major is the ring radius, minor the tube radius (minor < major).

- `major`: Length, positional 0, required
- `minor`: Length, positional 1, required
- `axis`: Str, named only, default "z"

```forma
field_to_solid(field_torus(8mm, 2mm), quality: "draft")
```

### field_capsule

`field_capsule(a: Any, b: Any, d?: Length; r?: Length) -> Field`

Implicit capsule field: the segment from a to b thickened by r (or d).

- `a`: Any, positional 0, required
- `b`: Any, positional 1, required
- `d`: Length, positional 2, default (or r)
- `r`: Length, named only, default (or d)

```forma
field_to_solid(field_capsule([0mm, 0mm, 0mm], [10mm, 0mm, 0mm], r: 2mm), quality: "draft")
```

### field_plane

`field_plane(normal: Any; offset?: Length) -> Field`

Half-space field: negative on the side opposite to normal, at distance offset from the origin. Unbounded: combine it with a bounded field through intersection (or `-`) before field_to_solid. Only the direction of normal matters.

- `normal`: Any, positional 0, required
- `offset`: Length, named only, default 0mm

```forma
field_to_solid(intersection([field_box([10mm, 10mm, 10mm]), field_plane([0mm, 0mm, 1mm])]), quality: "draft")
```

### field_noise

`field_noise(scale: Length, seed: Int; amp?: Length, bias?: Length) -> Field`

Unbounded value-noise field: amp * noise(p / scale) - bias, seed is required. The surface sits where noise = bias / amp, so amp only matters with a non-zero bias. Intersect or subtract it with a bounded field before field_to_solid.

- `scale`: Length, positional 0, required
- `seed`: Int, positional 1, required
- `amp`: Length, named only, default 1mm
- `bias`: Length, named only, default 0mm

```forma
field_to_solid(intersection([field_box([10mm, 10mm, 10mm]), field_noise(3mm, seed: 1, bias: 0.2mm)]), quality: "draft")
```

### field_worley

`field_worley(scale: Length, seed: Int, r: Length) -> Field`

Unbounded cellular field: spheres of radius r around one random point per cell of size scale (seed is required, nearest point searched in the 27 neighbouring cells). Subtract it from a bounded field for a porous body.

- `scale`: Length, positional 0, required
- `seed`: Int, positional 1, required
- `r`: Length, positional 2, required

```forma
field_to_solid(field_box([10mm, 10mm, 10mm]) - (field_worley(4mm, seed: 1, r: 1.2mm)), quality: "draft")
```

### twist

`twist(s: Solid, angle: Angle, over: Length; axis?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid`

Twists a solid about an axis: the cross-section rotates by angle for every over of length along axis (default z), measured from the centre. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.

- `s`: Solid, positional 0, required
- `angle`: Angle, positional 1, required
- `over`: Length, positional 2, required
- `axis`: Str, named only, default "z"
- `center`: Any, named only, default (origin)
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

Overload: `twist(s: Field, angle: Angle, over: Length; axis?: Str, center?: Any) -> Field`

```forma
twist(box([6mm, 6mm, 20mm]), angle: 90deg, over: 20mm, center: [3mm, 3mm, 0mm], quality: "draft")
```

### taper

`taper(s: Solid, scale_end: Any, over: Length; axis?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid`

Scales the cross-section linearly along axis (default z): scale 1 at the centre, scale_end (> 0, a plain number) at distance over. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.

- `s`: Solid, positional 0, required
- `scale_end`: Any, positional 1, required
- `over`: Length, positional 2, required
- `axis`: Str, named only, default "z"
- `center`: Any, named only, default (origin)
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

Overload: `taper(s: Field, scale_end: Any, over: Length; axis?: Str, center?: Any) -> Field`

```forma
taper(box([10mm, 10mm, 20mm]), scale_end: 0.5, over: 20mm, center: [5mm, 5mm, 0mm], quality: "draft")
```

### bend

`bend(s: Solid, angle: Angle, over: Length; axis?: Str, toward?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid`

Bends a solid along axis (default z) into an arc of angle per over of length, curving toward the toward axis (default x, or y when axis is x). The arc centre is at distance over/angle; the solid must stay inside it (E5332 otherwise). center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.

- `s`: Solid, positional 0, required
- `angle`: Angle, positional 1, required
- `over`: Length, positional 2, required
- `axis`: Str, named only, default "z"
- `toward`: Str, named only, default "x" ("y" if axis is x)
- `center`: Any, named only, default (origin)
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

Overload: `bend(s: Field, angle: Angle, over: Length; axis?: Str, toward?: Str, center?: Any) -> Field`

```forma
bend(box([6mm, 6mm, 20mm]), angle: 45deg, over: 20mm, quality: "draft")
```

### draft

`draft(s: Solid, angle: Angle; axis?: Str, pivot?: Length, quality?: Str, cell?: Length) -> Solid`

Draft angle on the walls: offsets the surface by tan(angle) * (t - pivot) along axis (default z), so vertical walls lean by angle. pivot defaults to the lowest point of the solid; abs(angle) < 79deg. Grid-limited: quality (draft|normal|fine) or cell, never both.

- `s`: Solid, positional 0, required
- `angle`: Angle, positional 1, required
- `axis`: Str, named only, default "z"
- `pivot`: Length, named only, default (lowest point along axis)
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

```forma
draft(box([10mm, 10mm, 10mm]), angle: 5deg, quality: "draft")
```

### shear

`shear(s: Solid, angle: Angle; axis?: Str, along?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid`

Shears a solid: points move along the along axis by tan(angle) per unit of the axis coordinate (default axis z, along x), zero at the centre. Volume is preserved. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.

- `s`: Solid, positional 0, required
- `angle`: Angle, positional 1, required
- `axis`: Str, named only, default "z"
- `along`: Str, named only, default "x" ("y" if axis is x)
- `center`: Any, named only, default (origin)
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

Overload: `shear(s: Field, angle: Angle; axis?: Str, along?: Str, center?: Any) -> Field`

```forma
shear(box([10mm, 10mm, 20mm]), angle: 20deg, quality: "draft")
```

### wave

`wave(s: Solid, amp: Length, period: Length; axis?: Str, along?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid`

Ripples a solid: points move along the along axis by amp * sin(2 pi t / period), with t the coordinate along axis (default z, along x) measured from the centre. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.

- `s`: Solid, positional 0, required
- `amp`: Length, positional 1, required
- `period`: Length, positional 2, required
- `axis`: Str, named only, default "z"
- `along`: Str, named only, default "x" ("y" if axis is x)
- `center`: Any, named only, default (origin)
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

Overload: `wave(s: Field, amp: Length, period: Length; axis?: Str, along?: Str, center?: Any) -> Field`

```forma
wave(box([6mm, 6mm, 30mm]), amp: 1mm, period: 10mm, quality: "draft")
```

### smooth_intersection

`smooth_intersection(a: Field, b: Field, k: Length) -> Field`

Smooth intersection of two fields; k is the blend radius. The result is never larger than the plain intersection.

- `a`: Field, positional 0, required
- `b`: Field, positional 1, required
- `k`: Length, positional 2, required

```forma
field_to_solid(smooth_intersection(field_box([10mm, 10mm, 10mm]), field_sphere(r: 6mm), k: 3mm), quality: "draft")
```

### smooth_difference

`smooth_difference(a: Field, b: Field, k: Length) -> Field`

Smooth difference a minus b of two fields; k is the blend radius. The result is never larger than the plain difference (a - b).

- `a`: Field, positional 0, required
- `b`: Field, positional 1, required
- `k`: Length, positional 2, required

```forma
field_to_solid(smooth_difference(field_box([10mm, 10mm, 10mm]), field_sphere(r: 4mm), k: 2mm), quality: "draft")
```

### smooth_union

`smooth_union(a: Field, b: Field, k: Length) -> Field`

Smooth union of two fields; k is the blend radius. Move a field with move(f, by: Vec3).

- `a`: Field, positional 0, required
- `b`: Field, positional 1, required
- `k`: Length, positional 2, required

```forma
field_to_solid(smooth_union(field_sphere(r: 5mm), move(field_sphere(r: 5mm), by: [6mm, 0mm, 0mm]), k: 3mm), quality: "draft")
```

### field_from_solid

`field_from_solid(s: Solid) -> Field`

Signed distance field of a closed solid; combine it with smooth_union and turn it back into a solid with field_to_solid.

- `s`: Solid, positional 0, required

```forma
field_to_solid(field_from_solid(sphere(d: 10mm)), quality: "draft")
```

### field_to_solid

`field_to_solid(f: Field; quality?: Str, cell?: Length) -> Solid`

Extract the solid of a field. quality (draft|normal|fine) sets the grid from the field bbox; cell sets it explicitly (never both).

- `f`: Field, positional 0, required
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

```forma
field_to_solid(field_sphere(r: 5mm), quality: "draft")
```

### blend

`blend(a: Solid, b: Solid, r: Length; quality?: Str, cell?: Length) -> Solid`

Smooth union of two solids; r is the blend distance (k of smooth_union). Sharp edges are rounded to the grid cell: quality (draft|normal|fine) or cell, never both.

- `a`: Solid, positional 0, required
- `b`: Solid, positional 1, required
- `r`: Length, positional 2, required
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

```forma
blend(sphere(d: 10mm), move(sphere(d: 10mm), by: [8mm, 0mm, 0mm]), r: 3mm, quality: "draft")
```

### grow

`grow(s: Solid, by: Length; quality?: Str, cell?: Length) -> Solid`

Expand a solid by `by` in every direction (rounded corners, grid-limited); quality (draft|normal|fine) or cell, never both.

- `s`: Solid, positional 0, required
- `by`: Length, positional 1, required
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

```forma
grow(sphere(d: 10mm), by: 1mm, quality: "draft")
```

### refine

`refine(s: Solid, max_edge: Length) -> Solid`

Subdivides the mesh edges longer than max_edge (exact midpoints, conforming, deterministic). The shape does not change: it prepares a solid for coordinate deformations. Triangle count grows roughly with (size / max_edge)^2.

- `s`: Solid, positional 0, required
- `max_edge`: Length, positional 1, required

```forma
refine(box(10mm), max_edge: 2mm)
```

### smooth

`smooth(s: Solid; iterations?: Int, lambda?: Any, method?: Str) -> Solid`

Moves the vertices of the mesh toward the average of their neighbours: iterations passes (default 10) with weight lambda in (0, 1] (default 0.5). method taubin (default) alternates a compensating step so the solid does not shrink; laplace shrinks it. Topology and colours are kept; sharp edges round off. Refine first for a smooth result on coarse meshes.

- `s`: Solid, positional 0, required
- `iterations`: Int, named only, default 10
- `lambda`: Any, named only, default 0.5
- `method`: Str, named only, default "taubin"

```forma
smooth(refine(box([10mm, 10mm, 10mm], align: "center"), max_edge: 2mm), iterations: 8)
```

### simplify

`simplify(s: Solid, tolerance: Length) -> Solid`

Reduces the triangle count by merging the vertices that fall in the same cell of a grid of side tolerance (each cluster becomes its average). Fails with E5332 when the result would no longer be a valid solid: use a smaller tolerance.

- `s`: Solid, positional 0, required
- `tolerance`: Length, positional 1, required

```forma
simplify(refine(box([10mm, 10mm, 10mm], align: "center"), max_edge: 1mm), tolerance: 2.5mm)
```

### remesh

`remesh(s: Solid; quality?: Str, cell?: Length) -> Solid`

Rebuilds the surface on a regular grid (signed-distance field and back): uniform triangles, small details lost. quality (draft|normal|fine) or cell, never both.

- `s`: Solid, positional 0, required
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

```forma
remesh(sphere(d: 10mm), quality: "draft")
```

### shrink

`shrink(s: Solid, by: Length; quality?: Str, cell?: Length) -> Solid`

Shrink a solid by `by` in every direction (inverse of grow); quality or cell, never both.

- `s`: Solid, positional 0, required
- `by`: Length, positional 1, required
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

```forma
shrink(sphere(d: 10mm), by: 1mm, quality: "draft")
```

### thicken

`thicken(s: Solid, t: Length; side?: Str, quality?: Str, cell?: Length) -> Solid`

Band of thickness `t` along the surface of a solid: side "outer" (default) is only the layer added outside it (grow minus the solid), "inner" is the inner shell, "both" is a band centred on the surface; quality or cell, never both.

- `s`: Solid, positional 0, required
- `t`: Length, positional 1, required
- `side`: Str, named only, default "outer"
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

```forma
thicken(sphere(d: 10mm), t: 1mm, side: "inner", quality: "draft")
```

### fillet

`fillet(s: Solid, r: Length; kind?: Str, edges?: Field, faces?: Field, quality?: Str, cell?: Length) -> Solid`

Round every edge of a solid with radius r (global, grid-limited, two or four field passes): kind convex (default) rounds outer edges, concave fills inner ones, both does both; details thinner than 2r vanish in convex. With `faces:` (a `faces(...)` field) only the sharp edges lying on those faces are rounded; not together with `edges:`. quality or cell, never both.

- `s`: Solid, positional 0, required
- `r`: Length, positional 1, required
- `kind`: Str, named only, default "convex"
- `edges`: Field, named only, default (all)
- `faces`: Field, named only, default (none)
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

```forma
fillet(box([10mm, 10mm, 10mm]), r: 1mm, kind: "convex", quality: "draft")
```

### lattice

`lattice(s: Solid, period: Length, thickness: Length; kind?: Str, thickness_end?: Length, grade_axis?: Str, grade_from?: Length, grade_to?: Length, quality?: Str, cell?: Length) -> Solid`

Fill a solid with a TPMS lattice: kind is "gyroid" (default), "schwarz-p" or "diamond"; period is the cell size, thickness the approximate wall (exact on average, thinner or thicker locally); quality or cell set the grid (use a grid finer than thickness).

- `s`: Solid, positional 0, required
- `period`: Length, positional 1, required
- `thickness`: Length, positional 2, required
- `kind`: Str, named only, default "gyroid"
- `thickness_end`: Length, named only, default (= thickness)
- `grade_axis`: Str, named only, default "z"
- `grade_from`: Length, named only, default (with thickness_end)
- `grade_to`: Length, named only, default (with thickness_end)
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

```forma
lattice(box(20mm), period: 8mm, thickness: 1.5mm, quality: "normal")
```

### displace

`displace(s: Solid, amp: Length, scale: Length, seed: Int; quality?: Str, cell?: Length) -> Solid`

Roughen a solid with value noise: amp is the amplitude, scale the feature size, seed is required and makes the result reproducible.

- `s`: Solid, positional 0, required
- `amp`: Length, positional 1, required
- `scale`: Length, positional 2, required
- `seed`: Int, positional 3, required
- `quality`: Str, named only, default "normal"
- `cell`: Length, named only, default (from quality)

```forma
displace(sphere(d: 10mm), amp: 0.5mm, scale: 3mm, seed: 1, quality: "draft")
```

## std::pattern

### linear_pattern

`linear_pattern(s: Solid, count: Int, step: Vec3) -> Solid`

Repeat a solid count times with a step vector.

- `s`: Solid, positional 0, required
- `count`: Int, positional 1, required
- `step`: Vec3, positional 2, required

Overload: `linear_pattern(s: Field, count: Int, step: Vec3) -> Any`

```forma
linear_pattern(cylinder(h: 5mm, d: 3mm), 4, [10mm, 0mm, 0mm])
```

### grid_pattern

`grid_pattern(s: Solid, nx: Int, ny: Int, dx: Length, dy: Length, align?: Str) -> Solid`

Repeat a solid on an nx by ny grid with spacing dx, dy.

- `s`: Solid, positional 0, required
- `nx`: Int, positional 1, required
- `ny`: Int, positional 2, required
- `dx`: Length, positional 3, required
- `dy`: Length, positional 4, required
- `align`: Str, positional 5, default "corner"

```forma
grid_pattern(cylinder(h: 5mm, d: 3mm), 3, 2, 10mm, 10mm)
```

### polar_pattern

`polar_pattern(s: Solid, count: Int, angle?: Angle, axis?: Any) -> Solid`

Repeat a solid count times around an axis.

- `s`: Solid, positional 0, required
- `count`: Int, positional 1, required
- `angle`: Angle, positional 2, default 360deg
- `axis`: Any, positional 3, default z

```forma
polar_pattern(move(cylinder(h: 5mm, d: 3mm), by: [10mm, 0mm, 0mm]), 6)
```

## std::shapes

### box

`box(size: Any, align?: Str) -> Solid`

Axis-aligned box; size is a Vec3 or a Length (cube). Default align is bottom.

- `size`: Any, positional 0, required
- `align`: Str, positional 1, default "bottom"

```forma
box([20mm, 10mm, 5mm], align: "center")
```

### cylinder

`cylinder(h: Length, d?: Length; r?: Length, d2?: Length, r2?: Length, segments?: Int, align?: Str) -> Solid`

Cylinder or cone along Z; give d or r (never both); d2/r2 set the top for a cone.

- `h`: Length, positional 0, required
- `d`: Length, positional 1, default (or r)
- `r`: Length, named only, default (or d)
- `d2`: Length, named only, default = d
- `r2`: Length, named only, default = r
- `segments`: Int, named only, default auto
- `align`: Str, named only, default "bottom"

```forma
cylinder(h: 10mm, d: 5mm)
```

### sphere

`sphere(d?: Length; r?: Length, segments?: Int, align?: Str) -> Solid`

Sphere; give d or r (never both).

- `d`: Length, positional 0, default (or r)
- `r`: Length, named only, default (or d)
- `segments`: Int, named only, default auto
- `align`: Str, named only, default "bottom"

```forma
sphere(d: 10mm)
```

### torus

`torus(major_r: Length, minor_r: Length, align?: Str) -> Solid`

Torus with 0 < minor_r < major_r.

- `major_r`: Length, positional 0, required
- `minor_r`: Length, positional 1, required
- `align`: Str, positional 2, default "bottom"

```forma
torus(10mm, 2mm)
```

### capsule

`capsule(h: Length, d?: Length; r?: Length, segments?: Int, align?: Str) -> Solid`

Cylinder with hemispherical caps; total height h >= 2r.

- `h`: Length, positional 0, required
- `d`: Length, positional 1, default (or r)
- `r`: Length, named only, default (or d)
- `segments`: Int, named only, default auto
- `align`: Str, named only, default "bottom"

```forma
capsule(h: 20mm, d: 6mm)
```

### polyhedron

`polyhedron(points: List, faces: List) -> Solid`

Closed solid from vertices and triangle (or polygon) faces given as index lists.

- `points`: List, positional 0, required
- `faces`: List, positional 1, required

```forma
polyhedron([[0mm, 0mm, 0mm], [10mm, 0mm, 0mm], [0mm, 10mm, 0mm], [0mm, 0mm, 10mm]], [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]])
```

### mesh

`mesh(path: Str, scale?: Num, unit?: Str) -> Solid`

Import a closed STL or OBJ file (path relative to the .forma file) as a solid.

- `path`: Str, positional 0, required
- `scale`: Num, positional 1, default 1
- `unit`: Str, positional 2, default "mm"

```forma
mesh("part.stl", scale: 1, unit: "mm")
```

### rect

`rect(size: Any, align?: Str; r?: Length) -> Shape2`

Rectangle profile; size is a Vec2 or a Length; r rounds the corners.

- `size`: Any, positional 0, required
- `align`: Str, positional 1, default "center"
- `r`: Length, named only, default 0mm

```forma
rect([20mm, 10mm], r: 2mm)
```

### circle

`circle(d?: Length; r?: Length, segments?: Int) -> Shape2`

Circle profile; give d or r (never both).

- `d`: Length, positional 0, default (or r)
- `r`: Length, named only, default (or d)
- `segments`: Int, named only, default auto

```forma
circle(d: 10mm)
```

### ellipse

`ellipse(size?: Vec2, ry?: Length; rx?: Length, segments?: Int) -> Shape2`

Ellipse profile: ellipse([a, b]) takes total sizes, ellipse(rx, ry) takes radii.

- `size`: Vec2, positional 0, default (or rx, ry)
- `ry`: Length, positional 1, default (with rx)
- `rx`: Length, named only, default (with ry)
- `segments`: Int, named only, default auto

Overload: `ellipse(rx: Length, ry: Length; segments?: Int) -> Shape2`

```forma
ellipse([20mm, 10mm])
```

### ngon

`ngon(n: Int, d?: Length; r?: Length, circumscribed?: Bool) -> Shape2`

Regular polygon with n >= 3 sides; give d or r (never both).

- `n`: Int, positional 0, required
- `d`: Length, positional 1, default (or r)
- `r`: Length, named only, default (or d)
- `circumscribed`: Bool, named only, default false

```forma
ngon(6, d: 10mm)
```

### polygon

`polygon(points: Any, holes?: Any) -> Shape2`

Polygon profile from a list of Vec2 points, with optional holes.

- `points`: Any, positional 0, required
- `holes`: Any, positional 1, default none

```forma
polygon([[0mm, 0mm], [10mm, 0mm], [5mm, 8mm]])
```

### slot2d

`slot2d(length: Length, width: Length, align?: Str) -> Shape2`

Stadium-shaped 2D slot; the longer side decides the orientation.

- `length`: Length, positional 0, required
- `width`: Length, positional 1, required
- `align`: Str, positional 2, default "center"

```forma
slot2d(20mm, 6mm)
```

### path

`path(points: List; closed?: Bool) -> Any`

Polyline path from Vec2 or Vec3 points.

- `points`: List, positional 0, required
- `closed`: Bool, named only, default false

```forma
path([[0mm, 0mm], [10mm, 0mm], [10mm, 10mm]])
```

### spline

`spline(points: List; closed?: Bool, segments?: Int) -> Any`

Smooth Catmull-Rom path through the given points.

- `points`: List, positional 0, required
- `closed`: Bool, named only, default false
- `segments`: Int, named only, default 8

```forma
spline([[0mm, 0mm], [10mm, 5mm], [20mm, 0mm]], segments: 12)
```

### arc

`arc(r: Length, angle: Angle; start?: Angle, segments?: Int) -> Any`

2D circular arc of radius r spanning angle.

- `r`: Length, positional 0, required
- `angle`: Angle, positional 1, required
- `start`: Angle, named only, default 0deg
- `segments`: Int, named only, default auto

```forma
arc(10mm, 90deg)
```

### helix

`helix(r: Length, pitch: Length, turns: Num; segments?: Int) -> Any`

3D helix around Z, starting at [r, 0, 0].

- `r`: Length, positional 0, required
- `pitch`: Length, positional 1, required
- `turns`: Num, positional 2, required
- `segments`: Int, named only, default auto

```forma
helix(5mm, 3mm, 2)
```

### offset_path

`offset_path(path: Any, delta: Length) -> Any`

Offset a 2D path sideways by delta (positive = left of travel).

- `path`: Any, positional 0, required
- `delta`: Length, positional 1, required

```forma
offset_path(path([[0mm, 0mm], [10mm, 0mm]]), 2mm)
```

## std::tolerance

### tol

`tol(nominal: Length, plus?: Length, minus?: Length; pm?: Length) -> Any`

Dimension with tolerance: tol(nominal, plus, minus) or tol(nominal, pm:).

- `nominal`: Length, positional 0, required
- `plus`: Length, positional 1, default 0mm
- `minus`: Length, positional 2, default 0mm
- `pm`: Length, named only, default none

```forma
tol(10mm, 0.1mm, 0.1mm)
```

### fit_gap

`fit_gap(kind: Str) -> Length`

Clearance gap of a named fit (none, press, snug, slide, loose, free).

- `kind`: Str, positional 0, required

```forma
fit_gap("slide")
```

### hole_comp

`hole_comp() -> Length`

Hole compensation of the current process.

```forma
hole_comp()
```

### process_capability

`process_capability() -> Length`

Process capability of the current process.

```forma
process_capability()
```

### in_tol

`in_tol(value: Length, d: Any) -> Bool`

True when a value lies within the tolerance of a Dim.

- `value`: Length, positional 0, required
- `d`: Any, positional 1, required

```forma
in_tol(10mm, tol(10mm, pm: 0.1mm))
```

### target

`target(d: Any) -> Length`

Target value of a Dim as a Length.

- `d`: Any, positional 0, required

```forma
target(tol(10mm, pm: 0.1mm))
```
