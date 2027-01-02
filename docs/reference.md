# Sloth: reference dei builtin (generata)

Generata da `sloth builtins --json` con `scripts/gen_language_ref.py`: **non modificare a mano**. Il registro ha 245 builtin (228 visible, 4 internal, 13 deprecated). Per esempi e per modulo: `sloth docs [--topic ...]`.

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
concat(a: List, b: List) -> List
    Concatenates two lists.
cos(a: Angle) -> Num
    Cosine of an angle (the argument needs `deg` or `rad`).
cross(a: Vec3, b: Vec3) -> Vec3
    Cross product of two 3D vectors.
cylindrical(r: Any, angle: Angle, z: Any) -> Any
    Vec3 from radius, Angle and height: [r*cos(a), r*sin(a), z].
distance(a: Any, b: Any) -> Any
    Distance between two points.
dot(a: Any, b: Any) -> Any
    Dot product of two vectors.
enumerate(l: List) -> List
    List of [index, element] pairs, index from 0.
filter(l: Any, f: Any) -> List
    Keeps the elements for which the predicate f returns true: filter(l, f).
flatten(l: List) -> List
    Flattens a list of lists by one level; non-list elements are kept.
floor(x: Any) -> Int
    Round down to an integer (drops the unit).
fold(l: Any, init: Any, f: Any) -> Any
    Left fold: fold(l, init, f) calls f(acc, element) for each element.
len(x: Any) -> Int
    Number of elements of a list.
lerp(a: Any, b: Any, t: Num) -> Any
    Linear interpolation between a and b at t in 0..1.
linspace(start: Any, stop: Any, count: Int) -> List
    List of count evenly spaced values from start to stop (inclusive).
map(l: Any, f: Any) -> List
    Applies a function to every element: map(l, f). f is a fn, a builtin or its name as a string.
max(a: Any, b?: Any) -> Any
    Larger of two values of the same dimension, or of a list (max(list)).
min(a: Any, b?: Any) -> Any
    Smaller of two values of the same dimension, or of a list (min(list)).
norm(v: Any) -> Any
    Length of a vector.
normalize(v: Any) -> Any
    Unit vector with the same direction (dimensionless).
polar(r: Any, angle: Angle) -> Any
    Vec2 from radius and Angle: [r*cos(a), r*sin(a)].
pow(x: Any, n: Int) -> Any
    Raise x to an integer power n.
rand(seed: Int, index: Int) -> Num
    Deterministic pseudo-random number in [0, 1) from a seed and an index.
range(start: Any, stop?: Any, step?: Any) -> List
    List from start up to (excluding) stop. `range(stop)` and `range(start, stop)` default to start = 0 and step = 1 (unitless values only; with a unit, step is required).
reverse(l: Any) -> Any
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
sort(l: List; desc?: Any) -> List
    Sorts numbers of the same dimension ascending (desc: true for descending).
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
zip(a: List, b: List) -> List
    List of [a, b] pairs, truncated to the shorter list.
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
```

## std::features

```text
bridge(s: Solid, face_a: Any, face_b: Any; r?: Length, steps?: Int, segments?: Int) -> Solid
    Connects two face selections or 3D points (`face_a`, `face_b`) on a Solid with a smooth continuous tube bridge.
cap(s: Solid) -> Solid
    Alias of `fill_hole`: caps open boundary loops of a Solid mesh.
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
fill_hole(s: Solid) -> Solid
    Caps every boundary edge loop of a Solid mesh.
hole(d: Any, depth: Length; fit?: Any, comp?: Bool) -> Solid
    Cylindrical void tool of diameter d and given depth.
hollow(s: Solid, wall: Length, open?: Str; method?: Str, quality?: Str, cell?: Length) -> Solid
    Hollow out a solid with the given wall; open selects an open face (bbox method, prismatic shapes). method: "offset" gives a uniform wall for any shape (open is not supported); quality or cell set the grid.
minkowski(a: Solid, b: Solid; quality?: Str, cell?: Length) -> Solid
    3D Minkowski sum of two Solids via SDF dilation.
pocket(size: Any, depth: Length) -> Solid
    Rectangular or profile-shaped void tool of given depth.
repair_mesh(s: Solid) -> Solid
    Welds near-duplicate vertices, removes degenerate/duplicate triangles, caps holes, and fixes winding.
rib(length: Length, height: Length, thickness: Length, taper?: Length) -> Solid
    Stiffening rib along X with optional taper.
rounded_box(size: Any, r: Length, align?: Str; segments?: Int) -> Solid
    Box with rounded edges of radius r.
separate_components(s: Solid) -> List
    Splits a Solid into a List<Solid> of its disconnected mesh components, sorted deterministically.
slot(w: Any, l: Length, depth: Length; fit?: Any, comp?: Bool) -> Solid
    Oblong void tool of width w and length l.
standoff(h: Length, d: Length, hole_d?: Length, hole_depth?: Length; fit?: Any) -> Solid
    Cylindrical standoff with an optional screw hole.
wrap(s: Solid; offset?: Length, quality?: Str, cell?: Length) -> Solid
    Watertight SDF shrinkwrap around a Solid with optional `offset`.
```

## std::geom2

```text
chamfer2d(shape: Shape2, c: Length) -> Shape2
    Chamfers every corner of a 2D Shape2 by distance `c`.
fillet2d(shape: Shape2, r: Length; segments?: Int) -> Shape2
    Rounds every corner of a 2D Shape2 with radius `r` and `segments` arc segments.
hatch(shape: Shape2; spacing?: Length, angle?: Angle, width?: Length, cross?: Any) -> Shape2
    2D linear or cross-hatch pattern clipped to `shape`.
minkowski2d(a: Shape2, b: Shape2) -> Shape2
    2D Minkowski sum of two Shape2 regions.
path_length(path: Any) -> Length
    Total arc length of a Path2 or Path3.
point_at(path: Any, t: Any) -> Any
    Point along a Path2 or Path3 at normalized arc-length parameter t in [0, 1].
resample(path: Any, count: Int) -> Any
    Resamples a Path2 or Path3 into `count` equally spaced points by arc length.
split_path(path: Any, t: Any) -> Any
    Splits a path at normalized parameter `t` in (0, 1), returning a list of two open paths.
svg_path(d: Str; scale?: Any, flip_y?: Any, segments?: Int) -> Any
    Parses an SVG path `d` string (M/L/H/V/C/S/Q/Z, relative & absolute) into a Path2.
tangent_at(path: Any, t: Any) -> Any
    Unit tangent vector along a Path2 or Path3 at normalized arc-length parameter t in [0, 1].
text2d(text: Str; size?: Length, stroke?: Length, spacing?: Any, align?: Str) -> Shape2
    Deterministic vector stroke font rendering of `text` into a 2D Shape2 for extrude, emboss, or engrave.
trim_path(path: Any, start: Any, end: Any) -> Any
    Extracts the open sub-path between normalized parameters `start` and `end` in [0, 1].
voronoi2d(bounds: Shape2; points?: Any, count?: Int, seed?: Int, wall?: Length, cells?: Any) -> Shape2
    2D Voronoi wall network (or cells when `cells: true`) clipped to `bounds`, from explicit `points` or deterministic `count`/`seed`.
```

## std::measure

```text
area(s: Solid) -> Area
    Area of a profile or surface area of a solid.
center_of_mass(s: Solid) -> Vec3
    Center of mass of a solid.
check_interferences(solids: List; tolerance?: Length) -> List
    Checks pairwise volumetric collisions among a list of Solids above `tolerance`, returning records `{ a, b, volume }`.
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
anchors(s: Solid) -> List
    List the custom named anchors defined on a solid or field (sorted).
armature(bones: List) -> Record
    Validates a skeleton and returns it as a record with a bones list. bones is a list of records {a: Vec3, b: Vec3, name?: Str} (rest segment of each bone) or a list of at least two points, which becomes a chain of bones between consecutive points. At most 256 bones; names must be unique. Use it as the arm argument of pose.
attach(child: Solid, to: Frame, from?: Any, offset?: Any, spin?: Angle) -> Solid
    Attach a child solid to a frame of a parent (from selects the child anchor).
bbox(s: Solid) -> BBox
    Bounding box with .min, .max, .size and .center.
bend(s: Solid, angle: Angle, over?: Length; axis?: Str, toward?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Bends a solid along axis (default z) into an arc of angle per over of length, curving toward the toward axis (default x, or y when axis is x). The arc centre is at distance over/angle; the solid must stay inside it (E5332 otherwise). center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
blend(a: Solid, b: Solid, r: Length; quality?: Str, cell?: Length) -> Solid
    Smooth union of two solids; r is the blend distance (k of smooth_union). Sharp edges are rounded to the grid cell: quality (draft|normal|fine) or cell, never both.
chamfer(s: Solid, c: Length; edges?: Field, faces?: Field, quality?: Str, cell?: Length) -> Solid
    Cuts a flat bevel of size c on the convex sharp edges (all edges of at least 30deg, or those given with `edges:`, or lying on the faces given with `faces:`). Computed in the field domain, so corners are approximate.
clip(target: Field; normal: Vec3, offset?: Length, keep?: Str) -> Field
    Clips a `Field` against a plane defined by `normal` and `offset` (`keep: "below"` keeps `dot(p, normal) <= offset`, `"above"` keeps `>= offset`). Preserves finite bounds.
crease(target: Field, mask: Field, depth: Length; width?: Length) -> Field
    Carves a crisp crease (`depth > 0`) or ridge (`depth < 0`) into a `Field` along the zero-set of `mask` with Gaussian width `width` (default `2mm`).
curve_deform(f: Field, path: Any; axis?: Any, up?: Any) -> Field
    Deforms a Field along a 3D path (`Path3`), mapping `axis` (default `Z`) to arc length along the curve.
cut_plane(target: Field; normal: Vec3, offset?: Length, keep?: Str) -> Field
    Alias for `clip`: cuts a `Field` along a plane (`normal`, `offset`, `keep`).
cutter(s: Solid) -> Solid
    Turn a solid into a void tool to be subtracted.
displace(s: Solid, amp: Length, scale: Length, seed: Int; quality?: Str, cell?: Length) -> Solid
    Roughen a solid with value noise: amp is the amplitude, scale the feature size, seed is required and makes the result reproducible.
draft(s: Solid, angle: Angle; axis?: Str, pivot?: Length, quality?: Str, cell?: Length) -> Solid
    Draft angle on the walls: offsets the surface by tan(angle) * (t - pivot) along axis (default z), so vertical walls lean by angle. pivot defaults to the lowest point of the solid; abs(angle) < 79deg. Grid-limited: quality (draft|normal|fine) or cell, never both.
edges(s: Solid; angle?: Angle, dir?: Str, kind?: Str, r?: Length, above?: Length, below?: Length, pos_axis?: Str, within_min?: Vec3, within_max?: Vec3) -> Field
    Selects the sharp edges of a solid (angle between face normals at least `angle`) as a Field of capsules of radius r. Pass it to fillet or chamfer with `edges:`. dir: any, x, y or z keeps edges parallel to an axis; kind: any, convex or concave; within_min/within_max (Vec3, each optional) keep only edges entirely inside that box.
emboss(target: Any, shape: Shape2; frame?: Frame, depth?: Length, quality?: Str, cell?: Length) -> Any
    Raises a 2D Shape2 relief onto a Field or Solid surface using a projection Frame.
engrave(target: Any, shape: Shape2; frame?: Frame, depth?: Length, quality?: Str, cell?: Length) -> Any
    Carves a 2D Shape2 recess into a Field or Solid surface using a projection Frame.
extrude(profile: Shape2, h: Length; twist?: Angle, scale?: Any) -> Solid
    Extrude a profile along +Z by h, optionally with twist and scale.
faces(s: Solid; dir?: Str, angle?: Angle, r?: Length) -> Field
    Selects the faces of a solid whose normal is within `angle` of `dir` (x, y, z, -x, -y or -z) as a Field, thickened by r. Combine with union, intersection or `-`.
ffd(s: Solid, grid: List; bounds?: Any, quality?: Str, cell?: Length) -> Solid
    Free-form deformation: moves a grid of control points and deforms the solid (or field) with them. grid is a list [x][y][z] of Vec3 offsets, with 2 to 32 points per axis (x slowest, z fastest); the grid spans bounds (a BBox or [min, max]), by default the bounding box of s, and offsets are interpolated trilinearly and held constant outside it. All-zero offsets are the identity. Grid-limited on a solid: quality (draft|normal|fine) or cell, never both.
field_box(size: Any; round?: Length) -> Field
    Implicit box field (SDF) centered at the origin; round rounds the edges (at most half the smallest side). Move it with move(f, by: Vec3).
field_capsule(a: Any, b: Any, d?: Length; r?: Length) -> Field
    Implicit capsule field: the segment from a to b thickened by r (or d).
field_cone(a: Any, b: Any, r1: Length, r2: Length) -> Field
    Rounded cone: a sphere of radius r1 at `a` and one of radius r2 at `b`, joined by the tangent surface (exact distance). Tapered limbs, tufts, tails. Needs a != b and a distance larger than |r1 - r2|, otherwise E5332.
field_cylinder(h: Length, d?: Length; r?: Length, axis?: Str) -> Field
    Implicit cylinder field centered at the origin, height h along axis (x|y|z, default z). Give d or r (never both).
field_ellipsoid(radii: Any) -> Field
    Ellipsoid field centered at the origin; `radii` is a Vec3 of semi-axes (> 0). A unit sphere scaled non-uniformly: exact for sign and meshing, not an exact distance.
field_from_solid(s: Solid) -> Field
    Signed distance field of a closed solid; combine it with smooth_union and turn it back into a solid with field_to_solid.
field_noise(scale: Length, seed: Int; amp?: Length, bias?: Length) -> Field
    Unbounded value-noise field: amp * noise(p / scale) - bias, seed is required. The surface sits where noise = bias / amp, so amp only matters with a non-zero bias. Intersect or subtract it with a bounded field before field_to_solid.
field_plane(normal: Any; offset?: Length) -> Field
    Half-space field: negative on the side opposite to normal, at distance offset from the origin. Unbounded: combine it with a bounded field through intersection (or `-`) before field_to_solid. Only the direction of normal matters.
field_skeleton(nodes: Any, radii: Any, edges: Any; k?: Length) -> Field
    Organic fused skeleton field from a 3D node graph (`nodes`, `radii`, `edges` as `[i, j]` index pairs) with blend `k`.
field_sphere(d?: Length; r?: Length) -> Field
    Implicit sphere field (SDF); turn it into a solid with field_to_solid. Give d or r (never both).
field_to_solid(f: Field; quality?: Str, cell?: Length, detail?: List, adaptive_curvature?: Bool) -> Solid
    Extract the solid of a field. quality (draft|normal|fine) sets the grid from the field bbox; cell sets it explicitly (never both).
field_torus(major: Length, minor: Length; axis?: Str) -> Field
    Implicit torus field around axis (x|y|z, default z); major is the ring radius, minor the tube radius (minor < major).
field_tube(path: Any; radii?: Any, r?: Length, r_end?: Length, rx?: Length, ry?: Length, rx_end?: Length, ry_end?: Length, k?: Length) -> Field
    Tube of rounded cones along an open path, one radius per path point (radii) or linear from r to r_end. Returns a Field, so it composes with smooth_union and paint. Each radius step must be smaller than the segment length, otherwise E5332.
field_worley(scale: Length, seed: Int, r: Length) -> Field
    Unbounded cellular field: spheres of radius r around one random point per cell of size scale (seed is required, nearest point searched in the 27 neighbouring cells). Subtract it from a bounded field for a porous body.
fillet(s: Solid, r: Length; kind?: Str, edges?: Field, faces?: Field, quality?: Str, cell?: Length) -> Solid
    Round every edge of a solid with radius r (global, grid-limited, two or four field passes): kind convex (default) rounds outer edges, concave fills inner ones, both does both; details thinner than 2r vanish in convex. With `faces:` (a `faces(...)` field) only the sharp edges lying on those faces are rounded; not together with `edges:`. quality or cell, never both.
frame(origin?: Vec3, x?: Vec3, z?: Vec3) -> Frame
    Coordinate frame from an origin and optional x and z directions.
groove_along(target: Any, path: Any; width?: Length, depth?: Length, bevel?: Length, quality?: Str, cell?: Length) -> Any
    Alias of `panel_cut`: carves a beveled seam groove along a Path3 on a Field or Solid.
ground(s: Solid; z?: Length) -> Solid
    Move a solid or field along Z so its bounding-box minimum rests at z (default 0mm).
grow(s: Solid, by: Length; quality?: Str, cell?: Length) -> Solid
    Expand a solid by `by` in every direction (rounded corners, grid-limited); quality (draft|normal|fine) or cell, never both.
has_anchor(s: Solid, name: Str) -> Bool
    Check whether a solid or field has a named custom anchor or valid bbox anchor token.
heightmap(source: Any; width?: Length, height?: Length, depth?: Length, base?: Length, invert?: Any) -> Solid
    Builds a closed solid relief plate from a PNG/PGM image path or a 2D numeric matrix (values in 0..1).
hex(s: Str) -> Color
    Color from a "#RRGGBB" or "#RRGGBBAA" string.
hull(l: List) -> Solid
    Convex hull of a non-empty list of solids, of 2D profiles (Shape2) or of 3D points (Vec3<Length>).
inflate(target: Field, mask: Field, amount: Length; falloff?: Length) -> Field
    Localized inflation of a `Field` where `mask <= 0`, smoothly decaying over `falloff` (default `2mm`).
intersection(l: ShapeList) -> Any
    Intersection of a non-empty list of solids or profiles.
lattice(s: Solid, period: Length, thickness: Length; kind?: Str, thickness_end?: Length, grade_axis?: Str, grade_from?: Length, grade_to?: Length, quality?: Str, cell?: Length) -> Solid
    Fill a solid with a TPMS lattice: kind is "gyroid" (default), "schwarz-p" or "diamond"; period is the cell size, thickness the approximate wall (exact on average, thinner or thicker locally); quality or cell set the grid (use a grid finer than thickness).
loft(sections: List, h?: Length; at?: LengthList, interp?: Str, samples?: Int, steps?: Int, guide?: Any) -> Solid
    Blend 2D sections along +Z; give the total height h or one level per section with at. With guide (an open path) the sections are scaled to follow the rail.
look_at(s: Solid, target: Vec3; forward?: Any, up?: Any) -> Solid
    Orient a solid or field around its bounding-box center so its `forward` direction (default [0, 1, 0]) points toward `target`.
mate_coaxial(s: Solid, from: Frame, to: Frame; offset?: Length) -> Solid
    Aligns a Solid coaxially from frame `from` to frame `to` with optional axial `offset`.
mate_coplanar(s: Solid, from: Frame, to: Frame; gap?: Length, flip?: Bool) -> Solid
    Mates a Solid planarly from frame `from` onto frame `to` (flipped face-to-face by default) with optional `gap`.
material(s: Any, color: Color; name?: Str) -> Solid
    Like paint (solid or field); `name` labels the material (not used by the exporters yet).
metaball(points: Any; radii?: Any, r?: Length, k?: Length) -> Field
    Smooth union of spheres at 3D points with uniform `r` or per-point `radii` and blend radius `k`.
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
paint(s: Any, color: Color) -> Solid
    Colors a solid or a field; the geometry (and the STL) does not change. The last paint wins. On a field, each triangle of field_to_solid takes the color of the dominant leaf (union: smaller distance, subtraction: the tool color on the cut face).
paint_by_normal(target: Any; dir: Vec3, color: Color, angle?: Angle) -> Solid
    Paints triangles/surface points of a `Field` or `Solid` whose normal is within `angle` (default `45deg`) of `dir`.
paint_cavity(target: Any; color: Color, threshold?: Num) -> Solid
    Paints concave creases and cavities of a `Field` or `Solid` exceeding `threshold` (default `0.08`).
paint_curvature(target: Any; color: Color, convex?: Bool, threshold?: Num) -> Solid
    Paints high-curvature regions of a `Field` or `Solid` (`convex: true` for exposed edges, `false` for cavities) exceeding `threshold` (default `0.08`).
paint_decal(target: Any, shape: Shape2, frame: Frame; color: Color, depth?: Length) -> Solid
    Projects a 2D `shape` along `frame` onto a `Field` or `Solid` within `depth` (default `2mm`) and paints the covered surface with `color` without changing the geometry.
paint_noise(target: Any; scale: Length, seed: Int, from: Color, to: Color) -> Solid
    Maps deterministic 3D value noise at `scale` and `seed` onto an Oklab gradient from `from` to `to` on a `Field` or `Solid`.
paint_where(s: Any, region: Field, color: Color) -> Solid
    Colors a field only where the `region` field is <= 0; the geometry does not change (a decal: eyes, mouth, cheeks). Triangles crossing a color edge are split (the surface is unchanged), so the edge is finer than the grid. The outermost paint_where wins.
paint_worley(target: Any; scale: Length, seed: Int, from: Color, to: Color) -> Solid
    Maps deterministic 3D Worley cellular noise at `scale` and `seed` onto an Oklab gradient from `from` to `to` on a `Field` or `Solid`.
palette(colors: List) -> List
    Checks a non-empty list of colors and returns it; index it with p[i].
panel_cut(target: Any, path: Any; width?: Length, depth?: Length, bevel?: Length, quality?: Str, cell?: Length) -> Any
    Carves a crisp beveled seam groove along a Path3 on a Field or Solid.
patch(source: List; thickness?: Length, u_steps?: Int, v_steps?: Int) -> Solid
    Builds a closed thickened surface solid from either 4 boundary Path3 curves (Coons patch) or a 2D grid of 3D control points (Bezier surface).
pinch(target: Field, mask: Field, depth: Length; width?: Length) -> Field
    Alias for `crease`: carves or pinches a `Field` along `mask == 0`.
pipe(path: Any, d?: Length; r?: Length, rx?: Length, ry?: Length, segments?: Int, r_end?: Length, r_at?: List, r_mid?: List, rx_end?: Length, ry_end?: Length, quality?: Any, cell?: Length) -> Solid
    Sweep a circle along an open or closed path (d or r). With r_end (open path only) the radius changes linearly along the arc length from r to r_end: a tapered tube for tails, tufts, limbs. The change |r_end - r| must be smaller than the path length, otherwise E5332. Optional cell sets the field resolution.
pose(s: Solid, arm: Any, pose: Any; falloff?: Length, quality?: Str, cell?: Length) -> Solid
    Poses a solid (or field) with a skeleton. arm is an armature (or a bones list); pose is a list with one transform per bone, or a record keyed by bone name (bones not named stay at rest). A transform is a record {rotate?: Vec3 of angles, move?: Vec3, pivot?: Vec3}: rotation (Rz*Ry*Rx, as rotate) about pivot, default the start of the bone, then move. Each point follows the bones near it, weighted by distance from the bone segment within falloff (default: mean bone length). All-rest poses are the identity. Grid-limited on a solid: quality (draft|normal|fine) or cell, never both.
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
rotate(s: Solid, by: Vec3; pivot?: Vec3, center?: Vec3) -> Any
    Rotate a solid by three angles about x, y, z (or a profile by one angle).
rotate_about(s: Solid, angle: Angle, axis: Vec3, pivot?: Vec3) -> Solid
    Rotate a solid by angle about an axis through an optional pivot.
rotate_to(s: Solid, from: Any, to: Any; about?: Vec3) -> Solid
    Rotate a solid or field by the shortest arc aligning direction `from` to `to` (optionally around `about`).
round2(shape: Shape2, r: Length) -> Shape2
    Round the corners of a 2D profile with radius r.
scale(s: Solid, by: Any; pivot?: Vec3, center?: Vec3) -> Solid
    Scale a solid or profile by a positive factor or vector.
shear(s: Solid, angle: Angle; axis?: Str, along?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Shears a solid: points move along the along axis by tan(angle) per unit of the axis coordinate (default axis z, along x), zero at the centre. Volume is preserved. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
shift(f: Frame, by: Vec3) -> Frame
    Move a frame by a vector.
shrink(s: Solid, by: Length; quality?: Str, cell?: Length) -> Solid
    Shrink a solid by `by` in every direction (inverse of grow); quality or cell, never both.
simplify(s: Solid, tolerance: Length) -> Solid
    Reduces the triangle count by merging the vertices that fall in the same cell of a grid of side tolerance (each cluster becomes its average). Fails with E5332 when the result would no longer be a valid solid: use a smaller tolerance.
skin_path(paths: Any; r?: Length, k?: Length) -> Field
    Organic fused skeleton field from a path or list of paths with radius `r` and junction blend `k`.
smooth(s: Solid; iterations?: Int, lambda?: Any, method?: Str, preserve_edges?: Bool, angle?: Angle) -> Solid
    Moves the vertices of the mesh toward the average of their neighbours: iterations passes (default 10) with weight lambda in (0, 1] (default 0.5). method taubin (default) alternates a compensating step so the solid does not shrink; laplace shrinks it. Topology and colours are kept; sharp edges round off. Refine first for a smooth result on coarse meshes.
smooth_difference(a: Field, b: Field, k: Length) -> Field
    Smooth difference a minus b of two fields; k is the blend radius. The result is never larger than the plain difference (a - b).
smooth_intersection(a: Field, b: Field, k: Length) -> Field
    Smooth intersection of two fields; k is the blend radius. The result is never larger than the plain intersection.
smooth_union(a: Field, b: Field, k: Length) -> Field
    Smooth union of two fields; k is the blend radius. Move a field with move(f, by: Vec3).
split(s: Solid, offset: Length; axis?: Str, side?: Str, anchors?: Bool) -> Solid
    Keeps one half of a solid, cut by the plane axis = offset: the part above it (side: "above", default) or below it. A plane beyond the kept side returns the solid unchanged; beyond the other side is an error. Anchors are not recomputed.
stamp(target: Any, source: Any; frame?: Frame, width?: Length, height?: Length, depth?: Length, tiling?: Any, invert?: Any, quality?: Str, cell?: Length) -> Any
    Projects a heightmap (PNG/PGM file or 2D numeric matrix) onto a Field or Solid using a Frame, with optional tiling.
sweep(profile: Shape2, path: Any; twist?: Angle, scale?: Any, guide?: Any) -> Solid
    Sweep a 2D profile along a path, optionally twisting and scaling. A closed path gives a ring without end caps: twist must then be a multiple of 360deg and scale 1. With guide (an open path, offset from the start of the path) the profile is scaled so its distance from the path follows the rail.
symmetric(s: Solid, axis?: Str; offset?: Length) -> Solid
    Union of a solid with its mirror image across the x, y or z plane (through the origin, or at distance offset along that axis).
taper(s: Solid, scale_end: Any, over?: Length; axis?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Scales the cross-section linearly along axis (default z): scale 1 at the centre, scale_end (> 0, a plain number) at distance over. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
thicken(s: Solid, t: Length; side?: Str, quality?: Str, cell?: Length) -> Solid
    Band of thickness `t` along the surface of a solid: side "outer" (default) is only the layer added outside it (grow minus the solid), "inner" is the inner shell, "both" is a band centred on the surface; quality or cell, never both.
thread(d: Length; pitch?: Length, length?: Length, depth?: Length, internal?: Any, lead_in?: Length, segments?: Int) -> Solid
    Builds a parametric ISO trapezoidal helical thread solid (external screw or internal cutter when `internal: true`).
to_frame(s: Solid, at: Frame) -> Solid
    Place a solid into a coordinate frame.
trim(s: Solid, plane?: Frame, keep?: Str; normal?: Vec3, offset?: Length) -> Solid
    Cut a solid with a plane (a Frame, or a normal with an offset).
twist(s: Solid, angle: Angle, over?: Length; axis?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Twists a solid about an axis: the cross-section rotates by angle for every over of length along axis (default z), measured from the centre. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
union(l: ShapeList) -> Any
    Union of a non-empty list of solids or profiles.
warp(s: Solid, f: Any; grid?: Any, bounds?: Any, quality?: Str, cell?: Length) -> Solid
    Deforms a solid (or field) with your own function: f takes a point (Vec3 in mm) and returns the displacement (Vec3 of lengths). f is sampled on a grid (default 5 points per axis, or an Int, or [nx, ny, nz], 2 to 32 each) over bounds (default: bounding box of s) and the displacements are interpolated trilinearly, so the result is deterministic and smooth but only as detailed as the grid. Grid-limited on a solid: quality (draft|normal|fine) or cell, never both.
wave(s: Solid, amp: Length, period: Length; axis?: Str, along?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Ripples a solid: points move along the along axis by amp * sin(2 pi t / period), with t the coordinate along axis (default z, along x) measured from the centre. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
with_anchor(s: Solid, name: Str, at: Frame) -> Solid
    Add a custom named anchor to a solid.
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
    Import a closed STL or OBJ file (path relative to the .sloth file) as a solid.
ngon(n: Int, d?: Length; r?: Length, circumscribed?: Bool) -> Shape2
    Regular polygon with n >= 3 sides; give d or r (never both).
offset_path(path: Any, delta: Length; join?: Str, up?: Any, segments?: Int) -> Any
    Offset a 2D or 3D path sideways by delta (positive = left of travel); join selects "miter" (default), "bevel", or "round" (with optional segments). For Path3, up sets the plane normal (auto-detected if omitted).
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
torus(major_r: Length, minor_r: Length, align?: Str; segments?: Int) -> Solid
    Torus with 0 < minor_r < major_r.
```

## std::spatial

```text
balance_check(s: Solid; support_plane?: Length) -> Record
    Checks whether a Solid's center of mass projects inside its support footprint.
closest_point(target: Any, p: Vec3) -> Record
    Closest point and signed distance from a 3D point to a Solid or Field.
distance_between(a: Any, b: Any) -> Length
    Minimum Euclidean distance between two Solids or Fields.
inertia_tensor(s: Solid; density?: Num) -> Record
    Computes mass, center of mass, and inertia tensor of a Solid.
intersects(a: Any, b: Any) -> Bool
    Returns true if two Solids or Fields overlap in space.
min_wall(s: Solid) -> Length
    Minimum wall thickness measurement of a Solid or Field.
project_path(target: Any, path2: Any, frame: Frame) -> Any
    Projects a 2D/3D path onto the surface of a Solid or Field.
ray_cast(target: Any, origin: Vec3, dir: Vec3) -> Record
    Casts a ray against a Solid or Field and returns hit point, normal, and distance.
section_area(s: Solid, z: Length) -> Area
    Cross-sectional area of a Solid or Field sliced by a plane at z or an axis.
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

# Internal (lowering targets)

## std::features

```text
hole_at(target: Solid, size?: Str; at?: Any, d?: Length, depth?: Length, head?: Str, insert?: Bool, clearance?: Str, fit?: Any, comp?: Bool) -> Solid
    Subtract vertical holes from the top of a solid at `[x, y]` points (through-hole when `depth` is omitted; `sloth 2.0;` `.hole(...)`).
```

## std::ops

```text
gradient(target: Any; from: Color, to: Color, axis?: Str, p0?: Vec3, p1?: Vec3) -> Solid
    Applies a deterministic Oklab color gradient between `from` and `to` along `axis` (`"x"`, `"y"`, `"z"`, default `"z"`) or between `p0` and `p1` on a `Field` or `Solid`.
place_on(child: Solid, target: Solid, from?: Any, to?: Any, offset?: Any, spin?: Angle) -> Solid
    Place a child solid or field onto a target solid or field using their anchors (default from: "bottom", to: "top").
variable_fillet(s: Solid, r_start: Length, r_end: Length; from?: Length, to?: Length, axis?: Str, edges?: Field, quality?: Str, cell?: Length) -> Solid
    Round the convex edges with a radius that changes linearly from r_start to r_end between the heights from and to along axis (constant outside). Variable-radius opening of the solid, limited to the edges selected with `edges:`. Details thinner than 2r vanish. quality or cell, never both.
```

# Deprecated (SLO-D0001)

## std::fasteners

```text
heat_insert_hole(size: Str, depth?: Length; fit?: Any, comp?: Bool) -> Solid
    Hole sized for a heat-set insert.
nut_trap(size: Str, depth?: Length; fit?: Any, comp?: Bool) -> Solid
    Hexagonal pocket that holds a nut.
screw_hole(size: Str, depth: Length; clearance?: Str, head?: Str) -> Solid
    Screw clearance hole, optionally with a counterbore or countersink head.
```

## std::ops

```text
instances(target: Solid, frames: List; k?: Length) -> Solid
    Places copies of a Field or Solid onto each Frame in a list (optional smooth-union radius k).
path_pattern(f: Any, path: Any, count?: Int; step?: Length, align?: Any, up?: Vec3, scale_range?: Any, jitter?: Any, seed?: Int, k?: Length) -> Field
    Copies of a Field at equal arc-length steps along a path (open or closed). With align: true the +z axis of the field follows the path tangent.
scatter(f: Any, count: Int, min: Any, max: Any, seed: Int; yaw?: Any, k?: Length) -> Field
    Copies of a Field at pseudo-random positions inside the box min..max. seed is required (deterministic: same seed, same result); yaw: true rotates each copy randomly around z.
```

## std::pattern

```text
grid_pattern(s: Solid, nx: Int, ny: Int, dx: Length, dy: Length, align?: Str) -> Solid
    Repeat a solid on an nx by ny grid with spacing dx, dy.
hex_pattern(target: Any, nx: Int, ny: Int, spacing: Length; align?: Str, k?: Length) -> Any
    Repeat a Solid or Field on an nx by ny hexagonal honeycomb grid with spacing.
linear_pattern(s: Solid, count: Int, step: Vec3) -> Solid
    Repeat a solid count times with a step vector.
polar_pattern(s: Solid, count: Int, angle?: Angle, axis?: Any) -> Solid
    Repeat a solid count times around an axis.
scatter_surface(target: Any, count: Int; seed?: Int, align_normal?: Any, min_dist?: Length) -> List
    Deterministic Poisson-disk surface sampling on a Solid or Field, returning a List<Frame>.
spherical_pattern(target: Any, count: Int; r?: Length, align_normal?: Any, k?: Length) -> Any
    Repeat a Solid or Field on a deterministic Fibonacci sphere of radius `r`.
surface_pattern(target: Any, item: Any, count: Int; seed?: Int, align_normal?: Any, min_dist?: Length, k?: Length) -> Any
    Samples `count` frames on `target` surface and places `item` (Solid or Field) at each frame.
```
