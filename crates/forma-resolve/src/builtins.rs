//! Simboli della libreria standard v1.2 (§9).

pub const PRELUDE_BUILTINS: &[&str] = &[
    // std::core
    "PI",
    "TAU",
    "abs",
    "sign",
    "min",
    "max",
    "clamp",
    "sqrt",
    "pow",
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "atan2",
    "floor",
    "ceil",
    "round",
    "round_to",
    "lerp",
    "range",
    "linspace",
    "len",
    "sum",
    "reverse",
    "slice",
    "rand",
    "str",
    "vec2",
    "vec3",
    "dot",
    "cross",
    "norm",
    "normalize",
    "distance",
    "angle_between",
    // std::shapes
    "box",
    "cylinder",
    "sphere",
    "torus",
    "field_sphere",
    "field_box",
    "field_cylinder",
    "field_torus",
    "field_capsule",
    "field_plane",
    "smooth_union",
    "field_from_solid",
    "edges",
    "chamfer",
    "field_to_solid",
    "blend",
    "grow",
    "shrink",
    "thicken",
    "fillet",
    "lattice",
    "displace",
    "rgb",
    "hex",
    "paint",
    "material",
    "oklch",
    "mix",
    "palette",
    "capsule",
    "polyhedron",
    "mesh",
    "rect",
    "circle",
    "ellipse",
    "ngon",
    "polygon",
    "slot2d",
    "path",
    "spline",
    "arc",
    "helix",
    "offset_path",
    "sweep",
    "loft",
    "pipe",
    // std::ops
    "union",
    "intersection",
    "hull",
    "cutter",
    "move",
    "rotate",
    "rotate_about",
    "scale",
    "mirror",
    "symmetric",
    "to_frame",
    "bbox",
    "anchor",
    "with_anchor",
    "frame",
    "shift",
    "attach",
    "offset",
    "round2",
    "extrude",
    "revolve",
    "project",
    "trim",
    // std::features & §9.5
    "hole",
    "slot",
    "pocket",
    "counterbore",
    "countersink",
    "drill",
    "cut_at",
    "standoff",
    "rib",
    "rounded_box",
    "chamfer_box",
    "hollow",
    // std::pattern
    "linear_pattern",
    "grid_pattern",
    "polar_pattern",
    // std::measure
    "volume",
    "area",
    "mass",
    "center_of_mass",
    "min_distance",
    "overlap_volume",
    "no_overlap",
    "contains",
    "component_count",
    // std::tolerance
    "tol",
    "fit_gap",
    "hole_comp",
    "process_capability",
    "in_tol",
    "target",
];

pub const FASTENERS_EXPORTS: &[&str] = &["fastener", "screw_hole", "nut_trap", "heat_insert_hole"];
pub const ENCLOSURE_EXPORTS: &[&str] = &["box_with_lid"];

pub fn is_callable_builtin(name: &str) -> bool {
    !matches!(name, "PI" | "TAU")
        && (PRELUDE_BUILTINS.contains(&name)
            || FASTENERS_EXPORTS.contains(&name)
            || ENCLOSURE_EXPORTS.contains(&name))
}

#[cfg(test)]
mod text_removed_tests {
    use super::is_callable_builtin;

    #[test]
    fn text_builtins_are_not_declared() {
        for n in ["text", "text2d", "text_cut"] {
            assert!(!is_callable_builtin(n), "`{n}` must not be a builtin");
        }
        assert!(is_callable_builtin("mesh"));
    }
}
