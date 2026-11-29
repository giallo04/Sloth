# Forma: reference dei builtin (generata)

Generata da `forma builtins --json` con `scripts\gen-language-ref.ps1`: **non modificare a mano**. Il registro ha 166 builtin. Per esempi e per modulo: `forma docs [--topic ...]`.

## std::core

```text
abs(x: Any) -> Any
    Absolute value of a number or quantity.
acos(x: Num) -> Angle
    Arc cosine; returns an Angle.
angle_between(a: Any, b: Any) -> Angle
    Angle between two vectors.
asin(x: Num) -> Angle
    Arc sine; returns an Angle.
atan(x: Num) -> Angle
    Arc tangent; returns an Angle.
atan2(y: Any, x: Any) -> Angle
    Angle of the point (x, y) from the +X axis.
ceil(x: Any) -> Int
    Round up to an integer (drops the unit).
clamp(x: Any, lo: Any, hi: Any) -> Any
    Limit a value to the range lo..hi.
cos(a: Angle) -> Num
    Cosine of an angle (the argument needs `deg` or `rad`).
cross(a: Vec3, b: Vec3) -> Vec3
    Cross product of two 3D vectors.
distance(a: Any, b: Any) -> Any
    Distance between two points.
dot(a: Any, b: Any) -> Any
    Dot product of two vectors.
floor(x: Any) -> Int
    Round down to an integer (drops the unit).
len(x: Any) -> Int
    Number of elements of a list.
lerp(a: Any, b: Any, t: Num) -> Any
    Linear interpolation between a and b at t in 0..1.
linspace(start: Any, stop: Any, count: Int) -> List
    List of count evenly spaced values from start to stop (inclusive).
max(a: Any, b: Any) -> Any
    Larger of two values of the same dimension.
min(a: Any, b: Any) -> Any
    Smaller of two values of the same dimension.
norm(v: Any) -> Any
    Length of a vector.
normalize(v: Any) -> Any
    Unit vector with the same direction (dimensionless).
pow(x: Any, n: Int) -> Any
    Raise x to an integer power n.
rand(seed: Int, index: Int) -> Num
    Deterministic pseudo-random number in [0, 1) from a seed and an index.
range(start: Any, stop?: Any, step?: Any) -> List
    List from start up to (excluding) stop. `range(stop)` and `range(start, stop)` default to start = 0 and step = 1 (unitless values only; with a unit, step is required).
reverse(l: List) -> List
    List in reverse order.
round(x: Any) -> Int
    Round to the nearest integer (drops the unit).
round_to(x: Any, step: Any) -> Any
    Round a value to a multiple of step.
section(s: Solid, offset: Length; axis?: Str) -> Shape2
    Cross-section of a solid at the plane axis = offset, as a Shape2. 2D coordinates: z gives (x, y), x gives (y, z), y gives (z, x).
sign(x: Any) -> Int
    Sign of a number: -1, 0 or 1.
sin(a: Angle) -> Num
    Sine of an angle (the argument needs `deg` or `rad`).
slice(l: List, from: Int, to: Int) -> List
    Sub-list from index from (inclusive) to index to (exclusive). On a solid it cuts a Shape2 section.
sqrt(x: Any) -> Any
    Square root.
str(x: Any) -> Str
    Convert a value to text.
sum(l: List) -> Any
    Sum of the elements of a list.
tan(a: Angle) -> Num
    Tangent of an angle (the argument needs `deg` or `rad`).
vec2(x: Any, y: Any) -> Vec2
    Build a 2D vector.
vec3(x: Any, y: Any, z: Any) -> Vec3
    Build a 3D vector.
```

## std::enclosure

```text
box_with_lid(inner: Vec3, wall?: Length; lid_t?: Length, lip_h?: Length, screw?: Str, insert?: Bool) -> Record
    Enclosure with lid; returns a record with .base, .lid and .lid_closed.
```

## std::fasteners

```text
fastener(size: Str) -> Record
    Dimensions of a metric fastener as a record (.d, .tap_d, ...).
heat_insert_hole(size: Str, depth?: Length; fit?: Any, comp?: Bool) -> Solid
    Hole sized for a heat-set insert.
nut_trap(size: Str, depth?: Length; fit?: Any, comp?: Bool) -> Solid
    Hexagonal pocket that holds a nut.
screw_hole(size: Str, depth: Length; clearance?: Str, head?: Str) -> Solid
    Screw clearance hole, optionally with a counterbore or countersink head.
```

## std::features

```text
chamfer_box(size: Any, c: Length, align?: Str) -> Solid
    Box with chamfered edges of size c.
counterbore(d: Any, depth: Length, head_d: Length, head_depth: Length; fit?: Any, comp?: Bool) -> Solid
    Hole with a cylindrical recess for a screw head.
countersink(d: Any, depth: Length, head_d: Length, angle?: Angle; fit?: Any, comp?: Bool) -> Solid
    Hole with a conical recess for a flat screw head.
cut_at(target: Solid, cutter: Solid, at: Any) -> Solid
    Subtract a void cutter from a target at a frame.
drill(target: Solid, at: Any, d: Any, depth?: Any; fit?: Any, comp?: Bool) -> Solid
    Subtract a hole from a target at a frame; the hole goes along -z of the frame.
hole(d: Any, depth: Length; fit?: Any, comp?: Bool) -> Solid
    Cylindrical void tool of diameter d and given depth.
hollow(s: Solid, wall: Length, open?: Str; method?: Str, quality?: Str, cell?: Length) -> Solid
    Hollow out a solid with the given wall; open selects an open face (bbox method, prismatic shapes). method: "offset" gives a uniform wall for any shape (open is not supported); quality or cell set the grid.
pocket(size: Any, depth: Length) -> Solid
    Rectangular or profile-shaped void tool of given depth.
rib(length: Length, height: Length, thickness: Length, taper?: Length) -> Solid
    Stiffening rib along X with optional taper.
rounded_box(size: Any, r: Length, align?: Str; segments?: Int) -> Solid
    Box with rounded edges of radius r.
slot(w: Any, l: Length, depth: Length; fit?: Any, comp?: Bool) -> Solid
    Oblong void tool of width w and length l.
standoff(h: Length, d: Length, hole_d?: Length, hole_depth?: Length; fit?: Any) -> Solid
    Cylindrical standoff with an optional screw hole.
```

## std::measure

```text
area(s: Solid) -> Area
    Area of a profile or surface area of a solid.
center_of_mass(s: Solid) -> Vec3
    Center of mass of a solid.
component_count(s: Solid) -> Int
    Number of disjoint connected components of a solid.
contains(outer: Solid, inner: Any) -> Any
    True when the outer solid contains the inner one.
mass(s: Solid) -> Mass
    Mass of a solid from the process density.
min_distance(a: Solid, b: Solid) -> Any
    Smallest distance between two solids.
no_overlap(a: Solid, b: Solid) -> Bool
    True when two solids do not intersect.
overlap_volume(a: Solid, b: Solid) -> Any
    Volume shared by two solids.
volume(s: Solid) -> Volume
    Volume of a solid.
```

## std::ops

```text
anchor(s: Solid, name: Str) -> Frame
    Named anchor of a solid as a Frame (face or point, e.g. "top").
attach(child: Solid, to: Frame, from?: Any, offset?: Any, spin?: Angle) -> Solid
    Attach a child solid to a frame of a parent (from selects the child anchor).
bbox(s: Solid) -> BBox
    Bounding box with .min, .max, .size and .center.
bend(s: Solid, angle: Angle, over: Length; axis?: Str, toward?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Bends a solid along axis (default z) into an arc of angle per over of length, curving toward the toward axis (default x, or y when axis is x). The arc centre is at distance over/angle; the solid must stay inside it (E5332 otherwise). center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
blend(a: Solid, b: Solid, r: Length; quality?: Str, cell?: Length) -> Solid
    Smooth union of two solids; r is the blend distance (k of smooth_union). Sharp edges are rounded to the grid cell: quality (draft|normal|fine) or cell, never both.
chamfer(s: Solid, c: Length; edges?: Field, faces?: Field, quality?: Str, cell?: Length) -> Solid
    Cuts a flat bevel of size c on the convex sharp edges (all edges of at least 30deg, or those given with `edges:`, or lying on the faces given with `faces:`). Computed in the field domain, so corners are approximate.
cutter(s: Solid) -> Solid
    Turn a solid into a void tool to be subtracted.
displace(s: Solid, amp: Length, scale: Length, seed: Int; quality?: Str, cell?: Length) -> Solid
    Roughen a solid with value noise: amp is the amplitude, scale the feature size, seed is required and makes the result reproducible.
draft(s: Solid, angle: Angle; axis?: Str, pivot?: Length, quality?: Str, cell?: Length) -> Solid
    Draft angle on the walls: offsets the surface by tan(angle) * (t - pivot) along axis (default z), so vertical walls lean by angle. pivot defaults to the lowest point of the solid; abs(angle) < 79deg. Grid-limited: quality (draft|normal|fine) or cell, never both.
edges(s: Solid; angle?: Angle, dir?: Str, kind?: Str, r?: Length, above?: Length, below?: Length, pos_axis?: Str, within_min?: Vec3, within_max?: Vec3) -> Field
    Selects the sharp edges of a solid (angle between face normals at least `angle`) as a Field of capsules of radius r. Pass it to fillet or chamfer with `edges:`. dir: any, x, y or z keeps edges parallel to an axis; kind: any, convex or concave; within_min/within_max (Vec3, each optional) keep only edges entirely inside that box.
extrude(profile: Shape2, h: Length; twist?: Angle, scale?: Any) -> Solid
    Extrude a profile along +Z by h, optionally with twist and scale.
f_bend(field: Field, angle: Angle, over: Length; axis?: Str, toward?: Str, center?: Any) -> Field
    Field version of bend.
f_mirror(field: Field; axis?: Str, offset?: Length) -> Field
    Mirrors a field across the plane axis = offset: the half at or above offset is kept and reflected onto the other side. The field must reach above offset.
f_repeat(field: Field, period: Length, count: Int; axis?: Str) -> Field
    Finite repetition of a field along one axis: count copies spaced by period, the first one in place (a negative period goes the other way). Chain calls for a grid. The result is valid for sign and meshing, not an exact distance.
f_shear(field: Field, angle: Angle; axis?: Str, along?: Str, center?: Any) -> Field
    Field version of shear.
f_taper(field: Field, scale_end: Any, over: Length; axis?: Str, center?: Any) -> Field
    Field version of taper.
f_twist(field: Field, angle: Angle, over: Length; axis?: Str, center?: Any) -> Field
    Field version of twist. Valid for sign and meshing, not an exact distance.
f_wave(field: Field, amp: Length, period: Length; axis?: Str, along?: Str, center?: Any) -> Field
    Field version of wave.
faces(s: Solid; dir?: Str, angle?: Angle, r?: Length) -> Field
    Selects the faces of a solid whose normal is within `angle` of `dir` (x, y, z, -x, -y or -z) as a Field, thickened by r. Combine with field_intersect or field_subtract.
field_box(size: Any; round?: Length) -> Field
    Implicit box field (SDF) centered at the origin; round rounds the edges (at most half the smallest side). Move it with move(f, by: Vec3).
field_capsule(a: Any, b: Any, d?: Length; r?: Length) -> Field
    Implicit capsule field: the segment from a to b thickened by r (or d).
field_cylinder(h: Length, d?: Length; r?: Length, axis?: Str) -> Field
    Implicit cylinder field centered at the origin, height h along axis (x|y|z, default z). Give d or r (never both).
field_from_solid(s: Solid) -> Field
    Signed distance field of a closed solid; combine it with smooth_union and turn it back into a solid with field_to_solid.
field_intersect(a: Field, b: Field) -> Field
    Exact intersection of two fields (maximum). One operand may be an unbounded field_plane.
field_noise(scale: Length, seed: Int; amp?: Length, bias?: Length) -> Field
    Unbounded value-noise field: amp * noise(p / scale) - bias, seed is required. The surface sits where noise = bias / amp, so amp only matters with a non-zero bias. Intersect or subtract it with a bounded field before field_to_solid.
field_plane(normal: Any; offset?: Length) -> Field
    Half-space field: negative on the side opposite to normal, at distance offset from the origin. Unbounded: combine it with a bounded field through field_intersect (or field_subtract) before field_to_solid. Only the direction of normal matters.
field_sphere(d?: Length; r?: Length) -> Field
    Implicit sphere field (SDF); turn it into a solid with field_to_solid. Give d or r (never both).
field_subtract(a: Field, b: Field) -> Field
    Exact difference a minus b of two fields.
field_to_solid(f: Field; quality?: Str, cell?: Length) -> Solid
    Extract the solid of a field. quality (draft|normal|fine) sets the grid from the field bbox; cell sets it explicitly (never both).
field_torus(major: Length, minor: Length; axis?: Str) -> Field
    Implicit torus field around axis (x|y|z, default z); major is the ring radius, minor the tube radius (minor < major).
field_union(a: Field, b: Field) -> Field
    Exact union of two fields (minimum). For a rounded join use smooth_union.
field_worley(scale: Length, seed: Int, r: Length) -> Field
    Unbounded cellular field: spheres of radius r around one random point per cell of size scale (seed is required, nearest point searched in the 27 neighbouring cells). Subtract it from a bounded field for a porous body.
fillet(s: Solid, r: Length; kind?: Str, edges?: Field, faces?: Field, quality?: Str, cell?: Length) -> Solid
    Round every edge of a solid with radius r (global, grid-limited, two or four field passes): kind convex (default) rounds outer edges, concave fills inner ones, both does both; details thinner than 2r vanish in convex. With `faces:` (a `faces(...)` field) only the sharp edges lying on those faces are rounded; not together with `edges:`. quality or cell, never both.
frame(origin?: Vec3, x?: Vec3, z?: Vec3) -> Frame
    Coordinate frame from an origin and optional x and z directions.
grow(s: Solid, by: Length; quality?: Str, cell?: Length) -> Solid
    Expand a solid by `by` in every direction (rounded corners, grid-limited); quality (draft|normal|fine) or cell, never both.
hex(s: Str) -> Color
    Color from a "#RRGGBB" or "#RRGGBBAA" string.
hull(l: List) -> Solid
    Convex hull of a non-empty list of solids.
intersection(l: ShapeList) -> Any
    Intersection of a non-empty list of solids or profiles.
lattice(s: Solid, period: Length, thickness: Length; kind?: Str, thickness_end?: Length, grade_axis?: Str, grade_from?: Length, grade_to?: Length, quality?: Str, cell?: Length) -> Solid
    Fill a solid with a TPMS lattice: kind is "gyroid" (default), "schwarz-p" or "diamond"; period is the cell size, thickness the approximate wall (exact on average, thinner or thicker locally); quality or cell set the grid (use a grid finer than thickness).
loft(sections: List, h?: Length; at?: LengthList, interp?: Str, samples?: Int, steps?: Int) -> Solid
    Blend 2D sections along +Z; give the total height h or one level per section with at.
material(s: Solid, color: Color; name?: Str) -> Solid
    Like paint; `name` labels the material (not used by the exporters yet).
mirror(s: Solid, normal: Vec3; offset?: Length) -> Solid
    Mirror a solid across the plane with the given normal; the plane goes through the origin unless offset (a distance along the normal) is given. Anchors are mirrored too.
mix(a: Color, b: Color, t: Num; space?: Str) -> Color
    Interpolates two colors (t in 0..=1, rounded to 8 bits). space: srgb (default, per channel) or oklab (perceptual).
move(s: Solid, by: Vec3) -> Any
    Translate a solid (by: Vec3) or a profile (by: Vec2).
offset(shape: Shape2, delta: Length, join?: Str) -> Shape2
    Grow or shrink by delta. A 2D profile takes join (miter, bevel or round); a solid behaves like grow (delta > 0) or shrink (delta < 0) and takes quality or cell, no join; a 2D path behaves like offset_path.
oklch(l: Num, c: Num, h: Angle, a?: Int) -> Color
    Color from OKLCH: lightness l in 0..=1, chroma c >= 0, hue h as an angle (alpha a defaults to 255). Out-of-gamut colors lose chroma until they fit sRGB.
paint(s: Solid, color: Color) -> Solid
    Colors a solid; the geometry (and the STL) does not change. The last paint wins.
palette(colors: List) -> List
    Checks a non-empty list of colors and returns it; index it with p[i].
pipe(path: Any, d?: Length; r?: Length, segments?: Int) -> Solid
    Sweep a circle along an open or closed path (d or r).
project(s: Solid, plane?: Frame) -> Shape2
    Shadow of a solid on a plane as a 2D profile.
refine(s: Solid, max_edge: Length) -> Solid
    Subdivides the mesh edges longer than max_edge (exact midpoints, conforming, deterministic). The shape does not change: it prepares a solid for coordinate deformations. Triangle count grows roughly with (size / max_edge)^2.
remesh(s: Solid; quality?: Str, cell?: Length) -> Solid
    Rebuilds the surface on a regular grid (signed-distance field and back): uniform triangles, small details lost. quality (draft|normal|fine) or cell, never both.
revolve(profile: Shape2, angle?: Angle; segments?: Int) -> Solid
    Revolve a profile around the Z axis (default full turn).
rgb(r: Int, g: Int, b: Int, a?: Int) -> Color
    Color from integer channels 0-255 (alpha `a` defaults to 255).
rotate(s: Solid, by: Vec3) -> Any
    Rotate a solid by three angles about x, y, z (or a profile by one angle).
rotate_about(s: Solid, angle: Angle, axis: Vec3, pivot?: Vec3) -> Solid
    Rotate a solid by angle about an axis through an optional pivot.
round2(shape: Shape2, r: Length) -> Shape2
    Round the corners of a 2D profile with radius r.
scale(s: Solid, by: Any) -> Solid
    Scale a solid or profile by a positive factor or vector.
shear(s: Solid, angle: Angle; axis?: Str, along?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Shears a solid: points move along the along axis by tan(angle) per unit of the axis coordinate (default axis z, along x), zero at the centre. Volume is preserved. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
shift(f: Frame, by: Vec3) -> Frame
    Move a frame by a vector.
shrink(s: Solid, by: Length; quality?: Str, cell?: Length) -> Solid
    Shrink a solid by `by` in every direction (inverse of grow); quality or cell, never both.
simplify(s: Solid, tolerance: Length) -> Solid
    Reduces the triangle count by merging the vertices that fall in the same cell of a grid of side tolerance (each cluster becomes its average). Fails with E5332 when the result would no longer be a valid solid: use a smaller tolerance.
smooth(s: Solid; iterations?: Int, lambda?: Any, method?: Str) -> Solid
    Moves the vertices of the mesh toward the average of their neighbours: iterations passes (default 10) with weight lambda in (0, 1] (default 0.5). method taubin (default) alternates a compensating step so the solid does not shrink; laplace shrinks it. Topology and colours are kept; sharp edges round off. Refine first for a smooth result on coarse meshes.
smooth_difference(a: Field, b: Field, k: Length) -> Field
    Smooth difference a minus b of two fields; k is the blend radius. The result is never larger than field_subtract.
smooth_intersection(a: Field, b: Field, k: Length) -> Field
    Smooth intersection of two fields; k is the blend radius. The result is never larger than field_intersect.
smooth_union(a: Field, b: Field, k: Length) -> Field
    Smooth union of two fields; k is the blend radius. Move a field with move(f, by: Vec3).
split(s: Solid, offset: Length; axis?: Str, side?: Str) -> Solid
    Keeps one half of a solid, cut by the plane axis = offset: the part above it (side: "above", default) or below it. A plane beyond the kept side returns the solid unchanged; beyond the other side is an error. Anchors are not recomputed.
sweep(profile: Shape2, path: Any; twist?: Angle, scale?: Any) -> Solid
    Sweep a 2D profile along a path, optionally twisting and scaling. A closed path gives a ring without end caps: twist must then be a multiple of 360deg and scale 1.
symmetric(s: Solid, axis?: Str; offset?: Length) -> Solid
    Union of a solid with its mirror image across the x, y or z plane (through the origin, or at distance offset along that axis).
taper(s: Solid, scale_end: Any, over: Length; axis?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Scales the cross-section linearly along axis (default z): scale 1 at the centre, scale_end (> 0, a plain number) at distance over. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
thicken(s: Solid, t: Length; side?: Str, quality?: Str, cell?: Length) -> Solid
    Band of thickness `t` along the surface of a solid: side "outer" (default) is only the layer added outside it (grow minus the solid), "inner" is the inner shell, "both" is a band centred on the surface; quality or cell, never both.
to_frame(s: Solid, at: Frame) -> Solid
    Place a solid into a coordinate frame.
trim(s: Solid, plane?: Frame, keep?: Str; normal?: Vec3, offset?: Length) -> Solid
    Cut a solid with a plane (a Frame, or a normal with an offset).
twist(s: Solid, angle: Angle, over: Length; axis?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Twists a solid about an axis: the cross-section rotates by angle for every over of length along axis (default z), measured from the centre. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
union(l: ShapeList) -> Any
    Union of a non-empty list of solids or profiles.
wave(s: Solid, amp: Length, period: Length; axis?: Str, along?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Ripples a solid: points move along the along axis by amp * sin(2 pi t / period), with t the coordinate along axis (default z, along x) measured from the centre. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
with_anchor(s: Solid, name: Str, at: Frame) -> Solid
    Add a custom named anchor to a solid.
```

## std::pattern

```text
grid_pattern(s: Solid, nx: Int, ny: Int, dx: Length, dy: Length, align?: Str) -> Solid
    Repeat a solid on an nx by ny grid with spacing dx, dy.
linear_pattern(s: Solid, count: Int, step: Vec3) -> Solid
    Repeat a solid count times with a step vector.
polar_pattern(s: Solid, count: Int, angle?: Angle, axis?: Any) -> Solid
    Repeat a solid count times around an axis.
```

## std::shapes

```text
arc(r: Length, angle: Angle; start?: Angle, segments?: Int) -> Any
    2D circular arc of radius r spanning angle.
box(size: Any, align?: Str) -> Solid
    Axis-aligned box; size is a Vec3 or a Length (cube). Default align is bottom.
capsule(h: Length, d?: Length; r?: Length, segments?: Int, align?: Str) -> Solid
    Cylinder with hemispherical caps; total height h >= 2r.
circle(d?: Length; r?: Length, segments?: Int) -> Shape2
    Circle profile; give d or r (never both).
cylinder(h: Length, d?: Length; r?: Length, d2?: Length, r2?: Length, segments?: Int, align?: Str) -> Solid
    Cylinder or cone along Z; give d or r (never both); d2/r2 set the top for a cone.
ellipse(size?: Vec2, ry?: Length; rx?: Length, segments?: Int) -> Shape2
    Ellipse profile: ellipse([a, b]) takes total sizes, ellipse(rx, ry) takes radii.
helix(r: Length, pitch: Length, turns: Num; segments?: Int) -> Any
    3D helix around Z, starting at [r, 0, 0].
mesh(path: Str, scale?: Num, unit?: Str) -> Solid
    Import a closed STL or OBJ file (path relative to the .forma file) as a solid.
ngon(n: Int, d?: Length; r?: Length, circumscribed?: Bool) -> Shape2
    Regular polygon with n >= 3 sides; give d or r (never both).
offset_path(path: Any, delta: Length) -> Any
    Offset a 2D path sideways by delta (positive = left of travel).
path(points: List; closed?: Bool) -> Any
    Polyline path from Vec2 or Vec3 points.
polygon(points: Any, holes?: Any) -> Shape2
    Polygon profile from a list of Vec2 points, with optional holes.
polyhedron(points: List, faces: List) -> Solid
    Closed solid from vertices and triangle (or polygon) faces given as index lists.
rect(size: Any, align?: Str; r?: Length) -> Shape2
    Rectangle profile; size is a Vec2 or a Length; r rounds the corners.
slot2d(length: Length, width: Length, align?: Str) -> Shape2
    Stadium-shaped 2D slot; the longer side decides the orientation.
sphere(d?: Length; r?: Length, segments?: Int, align?: Str) -> Solid
    Sphere; give d or r (never both).
spline(points: List; closed?: Bool, segments?: Int) -> Any
    Smooth Catmull-Rom path through the given points.
torus(major_r: Length, minor_r: Length, align?: Str) -> Solid
    Torus with 0 < minor_r < major_r.
```

## std::tolerance

```text
fit_gap(kind: Str) -> Length
    Clearance gap of a named fit (none, press, snug, slide, loose, free).
hole_comp() -> Length
    Hole compensation of the current process.
in_tol(value: Length, d: Any) -> Bool
    True when a value lies within the tolerance of a Dim.
process_capability() -> Length
    Process capability of the current process.
target(d: Any) -> Length
    Target value of a Dim as a Length.
tol(nominal: Length, plus?: Length, minus?: Length; pm?: Length) -> Any
    Dimension with tolerance: tol(nominal, plus, minus) or tol(nominal, pm:).
```
