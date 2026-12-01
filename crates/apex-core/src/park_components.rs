//! Point genera for a landscape: a bench, a tree, a luminaire.
//!
//! Style is a species (type-bound bools and `visible` formulas). Dimensions
//! a sample varies per instance — bench length, tree height, pole height —
//! stay off the species, because species values overwrite the instance.
//!
//! Materials `apex.wood`, `apex.foliage`, `apex.emissive` and `apex.shell`
//! scale normals (see [`crate::genus::render_normal_tag`]). `apex.shell` keeps
//! the element's own colour and stays out of the kernel union, so a trunk
//! made of several pieces does not become a boolean. The viewport reads the
//! tag; there is no lighting engine and no ground disc under a lamp.

use std::f64::consts::TAU;

use crate::component::{
    ComponentDefinition, ComponentSource, FrameSource, GeometryRecipe, LightEmission,
    PlacementOptions, ProfileSpec,
};
use crate::descriptor::Descriptor;
use crate::expr::Expr;
use crate::genus::{Species, SPECIES_PARAM};
use crate::genus_body::{Axis, BodyItem, BodyKind, GenusDef, PlanRep, RefGeom, RefKind, Shape, F};
use crate::genus_sketch::SketchItem;
use crate::param::{ParamMap, ParamSpec, ParamValue};
use crate::placement::PlacementKind;
use serde_json::json;

fn f(src: &str) -> F {
    F::parse(src).unwrap_or_else(|e| panic!("formula '{src}': {e}"))
}

fn ex(src: &str) -> Expr {
    f(src).0
}

fn solid(id: &str, shape: Shape, material: Option<&str>, visible: Option<&str>) -> BodyItem {
    let mut item = BodyItem::new(
        id,
        BodyKind::Solid {
            shape,
            glass: false,
            material: material.map(str::to_string),
        },
    );
    if let Some(formula) = visible {
        item.visible = Some(formula.into());
    }
    item
}

fn revolve(profile: &[&str], segments: u32) -> Shape {
    Shape::Revolve {
        profile: profile
            .chunks(2)
            .map(|pair| [pair[0].into(), pair[1].into()])
            .collect(),
        on: None,
        segments,
        sketch: None,
        normal: None,
        axis: None,
        angle: None,
        smooth: false,
    }
}

fn genus(refs: Vec<RefGeom>, body: Vec<BodyItem>) -> GenusDef {
    GenusDef {
        extends: None,
        placement: None,
        refs,
        body,
        dims: vec![],
        remove: vec![],
    }
}

fn extrude(width: Expr, depth: Expr, height: &str) -> GeometryRecipe {
    GeometryRecipe::Extrude {
        profile: ProfileSpec::Rectangle {
            width,
            height: depth,
        },
        frame: FrameSource::PlacementCurve { t: Expr::zero() },
        height: Expr::param(height),
    }
}

fn species(genus: &str, id: &str, name: &str, values: ParamMap) -> Species {
    Species {
        id: id.into(),
        genus: genus.into(),
        name: name.into(),
        values,
    }
}

fn line_ref(id: &str, from: [&str; 3], to: [&str; 3]) -> RefGeom {
    RefGeom {
        id: id.into(),
        kind: RefKind::Line {
            from: [from[0].into(), from[1].into(), from[2].into()],
            to: [to[0].into(), to[1].into(), to[2].into()],
        },
    }
}

fn tri_sketch(a: [&str; 2], b: [&str; 2], c: [&str; 2]) -> Vec<SketchItem> {
    vec![
        SketchItem::Line {
            a: [a[0].into(), a[1].into()],
            b: [b[0].into(), b[1].into()],
        },
        SketchItem::Line {
            a: [b[0].into(), b[1].into()],
            b: [c[0].into(), c[1].into()],
        },
        SketchItem::Line {
            a: [c[0].into(), c[1].into()],
            b: [a[0].into(), a[1].into()],
        },
    ]
}

#[allow(clippy::too_many_arguments)]
fn revolve_about(
    id: &str,
    axis: &str,
    normal: Axis,
    sketch: Vec<SketchItem>,
    segments: u32,
    material: &str,
    visible: Option<&str>,
    smooth: bool,
) -> BodyItem {
    solid(
        id,
        Shape::Revolve {
            profile: vec![],
            on: None,
            segments,
            sketch: Some(sketch),
            normal: Some(normal),
            axis: Some(axis.into()),
            angle: None,
            smooth,
        },
        Some(material),
        visible,
    )
}

/// Regular polygon in the sweep profile plane, centred on the path.
fn disk(radius: &str, n: usize) -> Vec<Vec<[F; 2]>> {
    let ring = (0..n)
        .map(|i| {
            let a = i as f64 * TAU / n as f64;
            [
                f(&format!("({radius}) * {:.6}", a.cos())),
                f(&format!("({radius}) * {:.6}", a.sin())),
            ]
        })
        .collect();
    vec![ring]
}

fn tube(id: &str, radius: &str, path: &[[&str; 3]], visible: Option<&str>) -> BodyItem {
    solid(
        id,
        Shape::Sweep {
            profile: disk(radius, 6),
            sketch: None,
            normal: None,
            along: None,
            path: path
                .iter()
                .map(|p| [p[0].into(), p[1].into(), p[2].into()])
                .collect(),
            bend: None,
            smooth: false,
        },
        Some("apex.shell"),
        visible,
    )
}

/// Round tube, 24 sides, smooth shading. `bend` fillets path corners.
fn round_tube(
    id: &str,
    radius: &str,
    path: &[[&str; 3]],
    bend: Option<&str>,
    visible: Option<&str>,
) -> BodyItem {
    solid(
        id,
        Shape::Sweep {
            profile: disk(radius, 24),
            sketch: None,
            normal: None,
            along: None,
            path: path
                .iter()
                .map(|p| [p[0].into(), p[1].into(), p[2].into()])
                .collect(),
            bend: bend.map(|s| s.into()),
            smooth: true,
        },
        Some("apex.shell"),
        visible,
    )
}

/// Smooth solid of revolution about local Y. `profile` is `(r, y)` pairs.
fn turned(
    id: &str,
    profile: &[&str],
    segments: u32,
    material: &str,
    visible: Option<&str>,
) -> BodyItem {
    solid(
        id,
        Shape::Revolve {
            profile: profile
                .chunks(2)
                .map(|pair| [pair[0].into(), pair[1].into()])
                .collect(),
            on: None,
            segments,
            sketch: None,
            normal: None,
            axis: None,
            angle: None,
            smooth: true,
        },
        Some(material),
        visible,
    )
}

/// Extruded rounded rectangle. `normal` picks the sketch plane; `a`/`b` are
/// opposite corners in that plane, `depth` the extrusion range.
#[allow(clippy::too_many_arguments)]
fn eased(
    id: &str,
    normal: Axis,
    a: [&str; 2],
    b: [&str; 2],
    radius: &str,
    depth: [&str; 2],
    material: &str,
    visible: Option<&str>,
) -> BodyItem {
    solid(
        id,
        Shape::Prism {
            normal,
            on: None,
            loops: vec![],
            sketch: Some(vec![SketchItem::RoundRect {
                a: [a[0].into(), a[1].into()],
                b: [b[0].into(), b[1].into()],
                radius: radius.into(),
            }]),
            depth: [depth[0].into(), depth[1].into()],
            smooth: true,
        },
        Some(material),
        visible,
    )
}

fn canopy_plan() -> PlanRep {
    let n = 12;
    let lines = (0..n)
        .map(|i| {
            let a0 = i as f64 * TAU / n as f64;
            let a1 = (i + 1) as f64 * TAU / n as f64;
            [
                f(&format!("canopy / 2 * {:.6}", a0.cos())),
                f(&format!("canopy / 2 * {:.6}", a0.sin())),
                f(&format!("canopy / 2 * {:.6}", a1.cos())),
                f(&format!("canopy / 2 * {:.6}", a1.sin())),
            ]
        })
        .collect();
    PlanRep::Symbol { lines }
}

const SEAT: &str = "table + bin < 0.5";
const BACK: &str = "back > 0.5 and table + bin < 0.5";
const LOW: &str = "back < 0.5 and table + bin < 0.5";
const BROAD: &str = "conifer < 0.5";
const CONIFER: &str = "conifer > 0.5";

/// Contemporary street furniture on one genus. A bench is two bent steel
/// tubes (real corner radii) and eased wood slats. A backless seat stops at
/// the bearer. A table is a soft-cornered top on four round legs. A litter
/// bin is a flared vessel with a ring lid. Species pick which body is shown.
pub(crate) fn bench() -> ComponentDefinition {
    let mut body = Vec::new();
    // Tube centreline. The cap of a vertical end sits on y = 0, so the leg
    // meets the ground instead of floating a radius above it.
    let sx = "length / 2 - 0.07";
    let front_z = "depth / 2 - 0.05";
    let rear_z = "-depth / 2 + 0.02";
    let knee = "height - 0.055";
    for (side, x) in [("l", format!("-({sx})")), ("r", format!("({sx})"))] {
        let x = x.as_str();
        body.push(round_tube(
            &format!("frame-{side}"),
            "0.016",
            &[
                [x, "0", front_z],
                [x, knee, front_z],
                [x, knee, rear_z],
                [x, "height + 0.42", rear_z],
            ],
            Some("0.06"),
            Some(BACK),
        ));
        body.push(round_tube(
            &format!("rail-{side}"),
            "0.016",
            &[[x, "0", front_z], [x, knee, front_z], [x, knee, rear_z]],
            Some("0.06"),
            Some(LOW),
        ));
    }
    body.push(round_tube(
        "stretcher",
        "0.01",
        &[
            [&format!("-({sx})"), "0.14", front_z],
            [&format!("({sx})"), "0.14", front_z],
        ],
        None,
        Some(SEAT),
    ));
    body.push(round_tube(
        "stretcher-rear",
        "0.01",
        &[
            [&format!("-({sx})"), "0.14", rear_z],
            [&format!("({sx})"), "0.14", rear_z],
        ],
        None,
        Some(BACK),
    ));
    // Five eased slats. Gaps stay small so the seat reads as one surface.
    let slat_w = "(depth - 0.096) / 5";
    let pitch = "(depth - 0.096) / 5 + 0.01";
    for i in 0..5 {
        let z0 = format!("-depth / 2 + 0.028 + {i} * ({pitch})");
        let z1 = format!("-depth / 2 + 0.028 + {i} * ({pitch}) + ({slat_w})");
        body.push(eased(
            &format!("slat-{i}"),
            Axis::X,
            [&z0, "height - 0.026"],
            [&z1, "height"],
            "0.006",
            ["length / 2 - 0.02", "-(length / 2 - 0.02)"],
            "apex.wood",
            Some(SEAT),
        ));
    }
    for i in 0..3 {
        let y0 = format!("height + 0.08 + {i} * 0.071");
        let y1 = format!("height + 0.08 + {i} * 0.071 + 0.052");
        body.push(eased(
            &format!("back-{i}"),
            Axis::X,
            ["-depth / 2 + 0.004", &y0],
            ["-depth / 2 + 0.042", &y1],
            "0.006",
            ["length / 2 - 0.05", "-(length / 2 - 0.05)"],
            "apex.wood",
            Some(BACK),
        ));
    }
    body.push(eased(
        "table-top",
        Axis::Y,
        ["-length / 2", "-depth / 2"],
        ["length / 2", "depth / 2"],
        "0.045",
        ["height - 0.028", "height"],
        "apex.wood",
        Some("table > 0.5"),
    ));
    for (name, x, z) in [
        ("a", "-(length / 2 - 0.09)", "-(depth / 2 - 0.09)"),
        ("b", "length / 2 - 0.09", "-(depth / 2 - 0.09)"),
        ("c", "-(length / 2 - 0.09)", "depth / 2 - 0.09"),
        ("d", "length / 2 - 0.09", "depth / 2 - 0.09"),
    ] {
        body.push(round_tube(
            &format!("table-leg-{name}"),
            "0.02",
            &[[x, "0", z], [x, "height - 0.02", z]],
            None,
            Some("table > 0.5"),
        ));
    }
    let inset_x = "length / 2 - 0.09";
    let inset_z = "depth / 2 - 0.09";
    let apron_y = "height - 0.08";
    body.push(round_tube(
        "apron-front",
        "0.012",
        &[
            [&format!("-({inset_x})"), apron_y, &format!("-({inset_z})")],
            [&format!("({inset_x})"), apron_y, &format!("-({inset_z})")],
        ],
        None,
        Some("table > 0.5"),
    ));
    body.push(round_tube(
        "apron-back",
        "0.012",
        &[
            [&format!("-({inset_x})"), apron_y, inset_z],
            [&format!("({inset_x})"), apron_y, inset_z],
        ],
        None,
        Some("table > 0.5"),
    ));
    body.push(round_tube(
        "apron-left",
        "0.012",
        &[
            [&format!("-({inset_x})"), apron_y, &format!("-({inset_z})")],
            [&format!("-({inset_x})"), apron_y, inset_z],
        ],
        None,
        Some("table > 0.5"),
    ));
    body.push(round_tube(
        "apron-right",
        "0.012",
        &[
            [inset_x, apron_y, &format!("-({inset_z})")],
            [inset_x, apron_y, inset_z],
        ],
        None,
        Some("table > 0.5"),
    ));
    // Flared steel vessel, open at the top, with a wood ring for the throw hole.
    body.push(turned(
        "bin-body",
        &[
            "0.150",
            "0.025",
            "0.168",
            "0.012",
            "0.168",
            "0",
            "0.186",
            "0",
            "0.196",
            "0.06",
            "0.206",
            "height * 0.70",
            "0.222",
            "height * 0.88",
            "0.234",
            "height * 0.96",
            "0.234",
            "height",
            "0.196",
            "height",
            "0.188",
            "height * 0.93",
            "0.176",
            "height * 0.20",
            "0.156",
            "0.05",
            "0.150",
            "0.05",
        ],
        32,
        "apex.shell",
        Some("bin > 0.5"),
    ));
    body.push(turned(
        "bin-lid",
        &[
            "0.055",
            "height * 0.905",
            "0.175",
            "height * 0.905",
            "0.175",
            "height * 0.965",
            "0.048",
            "height * 0.965",
        ],
        32,
        "apex.wood",
        Some("bin > 0.5"),
    ));
    ComponentDefinition {
        opening: None,
        default_species: Some("apex.bench.with-back".into()),
        genus: Some(genus(vec![], body)),
        id: "apex.bench".into(),
        display_name: "Bench".into(),
        category: "furniture".into(),
        source: ComponentSource::BuiltIn,
        placement: PlacementKind::Point,
        placement_options: PlacementOptions::default(),
        params: vec![
            ParamSpec::text(SPECIES_PARAM, "Species", "apex.bench.with-back"),
            // Type-bound so a species can set them (a table is taller than a
            // bench). An instance value that differs derives a new species.
            ParamSpec::length("length", "Length", 1.8)
                .with_range(Some(0.4), Some(4.0))
                .as_type(),
            ParamSpec::length("height", "Height", 0.45)
                .with_range(Some(0.3), Some(1.2))
                .as_type(),
            ParamSpec::length("depth", "Depth", 0.48)
                .with_range(Some(0.3), Some(1.2))
                .as_type(),
            ParamSpec::flag("back", "Back", true).as_type(),
            ParamSpec::flag("table", "Table", false).as_type(),
            ParamSpec::flag("bin", "Bin", false).as_type(),
        ],
        recipe: extrude(Expr::param("length"), Expr::param("depth"), "height"),
        descriptor: Descriptor::new(
            "Street furniture: a bench of bent steel tube and eased wood slats, facing local +z. The back is the same tube rising at the rear. Species choose a back, a backless seat, a table with a soft-cornered top, or a flared litter bin.",
        )
        .points("point: one plan point. Rotation yaws the seat; local +z is the direction people face.")
        .constraint("length, height and depth are metres")
        .example(
            "Bench facing +z",
            json!({"component": "apex.bench", "points": [[0, 0, 0]]}),
        ),
        host_cut: None,
        level_height_params: vec![],
        ifc_entity: Some("IfcFurnishingElement".into()),
        joinable: false,
        viewport_edit: false,
        light: None,
    }
}

fn trunk(body: &mut Vec<BodyItem>) {
    let mut flare = solid(
        "flare",
        revolve(
            &[
                "0",
                "0",
                "trunk / 2 * 1.65",
                "0",
                "trunk / 2 * 1.15",
                "height * 0.05",
                "trunk / 2 * 0.9",
                "height * 0.12",
                "0",
                "height * 0.12",
            ],
            7,
        ),
        Some("apex.shell"),
        None,
    );
    // Canopy circle in plan. The cut still shows the trunk; the crown is above it.
    flare.plan = canopy_plan();
    body.push(flare);
    body.push(tube(
        "trunk-low",
        "trunk / 2 * 1.05",
        &[
            ["0", "height * 0.05", "0"],
            ["canopy * 0.035", "height * 0.30", "canopy * 0.018"],
        ],
        None,
    ));
    body.push(tube(
        "trunk-mid",
        "trunk / 2 * 0.62",
        &[
            ["canopy * 0.02", "height * 0.22", "canopy * 0.01"],
            ["-canopy * 0.04", "height * 0.46", "canopy * 0.03"],
            ["canopy * 0.05", "height * 0.62", "-canopy * 0.02"],
        ],
        None,
    ));
    body.push(tube(
        "trunk-top",
        "trunk / 2 * 0.34",
        &[
            ["canopy * 0.03", "height * 0.54", "-canopy * 0.01"],
            ["canopy * 0.09", "height * 0.74", "canopy * 0.04"],
        ],
        None,
    ));
}

fn broad_limbs(body: &mut Vec<BodyItem>) {
    let r = "trunk / 2 * 0.42";
    body.push(tube(
        "limb-a",
        r,
        &[
            ["0", "height * 0.48", "0"],
            ["canopy * 0.18", "height * 0.60", "canopy * 0.06"],
            ["canopy * 0.40", "height * 0.70", "canopy * 0.12"],
        ],
        Some(BROAD),
    ));
    body.push(tube(
        "limb-b",
        r,
        &[
            ["0", "height * 0.44", "0"],
            ["-canopy * 0.16", "height * 0.56", "-canopy * 0.08"],
            ["-canopy * 0.38", "height * 0.66", "-canopy * 0.16"],
        ],
        Some(BROAD),
    ));
    body.push(tube(
        "limb-c",
        r,
        &[
            ["0", "height * 0.52", "0"],
            ["canopy * 0.05", "height * 0.62", "-canopy * 0.20"],
            ["canopy * 0.12", "height * 0.74", "-canopy * 0.40"],
        ],
        Some(BROAD),
    ));
}

fn crown_blob(
    refs: &mut Vec<RefGeom>,
    body: &mut Vec<BodyItem>,
    id: &str,
    center: [&str; 3],
    radii: [&str; 2],
) {
    let [cx, cy, cz] = center;
    let [rx, rz] = radii;
    let axis = format!("{id}-axis");
    let left = format!("({cx}) - ({rx})");
    let right = format!("({cx}) + ({rx})");
    let out = format!("({cz}) + ({rz})");
    refs.push(line_ref(&axis, [&left, cy, cz], [&right, cy, cz]));
    body.push(revolve_about(
        id,
        &axis,
        Axis::Y,
        tri_sketch([&left, cz], [cx, &out], [&right, cz]),
        6,
        "apex.foliage",
        Some(BROAD),
        false,
    ));
}

fn whorl(
    refs: &mut Vec<RefGeom>,
    body: &mut Vec<BodyItem>,
    id: &str,
    foot: [&str; 3],
    tip_y: &str,
    radius: &str,
) {
    let [ox, oz, y0] = foot;
    let axis = format!("{id}-axis");
    let wide_x = format!("({ox}) + ({radius})");
    let wide_y = format!("({y0}) + (({tip_y}) - ({y0})) * 0.16");
    refs.push(line_ref(&axis, [ox, y0, oz], [ox, tip_y, oz]));
    body.push(revolve_about(
        id,
        &axis,
        Axis::Z,
        tri_sketch([ox, y0], [&wide_x, &wide_y], [ox, tip_y]),
        6,
        "apex.foliage",
        Some(CONIFER),
        false,
    ));
}

/// A tree: flared leaning trunk, a few limbs, and an irregular crown.
/// A conifer is the same trunk under four offset branch whorls.
pub(crate) fn tree() -> ComponentDefinition {
    let mut refs = Vec::new();
    let mut body = Vec::new();
    trunk(&mut body);
    broad_limbs(&mut body);
    body.push(solid(
        "crown",
        revolve(
            &[
                "0",
                "height * 0.46",
                "canopy / 2 * 0.28",
                "height * 0.52",
                "canopy / 2 * 0.50",
                "height * 0.64",
                "canopy / 2 * 0.58",
                "height * 0.74",
                "canopy / 2 * 0.42",
                "height * 0.86",
                "canopy / 2 * 0.18",
                "height * 0.96",
                "0",
                "height",
            ],
            8,
        ),
        Some("apex.foliage"),
        Some(BROAD),
    ));
    crown_blob(
        &mut refs,
        &mut body,
        "blob-a",
        ["canopy * 0.34", "height * 0.72", "canopy * 0.10"],
        ["canopy * 0.20", "canopy * 0.16"],
    );
    crown_blob(
        &mut refs,
        &mut body,
        "blob-b",
        ["-canopy * 0.30", "height * 0.68", "-canopy * 0.12"],
        ["canopy * 0.18", "canopy * 0.20"],
    );
    crown_blob(
        &mut refs,
        &mut body,
        "blob-c",
        ["canopy * 0.06", "height * 0.78", "-canopy * 0.32"],
        ["canopy * 0.16", "canopy * 0.18"],
    );
    whorl(
        &mut refs,
        &mut body,
        "whorl-0",
        ["canopy * 0.02", "0", "height * 0.26"],
        "height * 0.52",
        "canopy / 2",
    );
    whorl(
        &mut refs,
        &mut body,
        "whorl-1",
        ["-canopy * 0.03", "canopy * 0.02", "height * 0.40"],
        "height * 0.68",
        "canopy / 2 * 0.76",
    );
    whorl(
        &mut refs,
        &mut body,
        "whorl-2",
        ["canopy * 0.015", "-canopy * 0.025", "height * 0.54"],
        "height * 0.82",
        "canopy / 2 * 0.52",
    );
    whorl(
        &mut refs,
        &mut body,
        "whorl-3",
        ["0", "canopy * 0.01", "height * 0.68"],
        "height",
        "canopy / 2 * 0.30",
    );
    ComponentDefinition {
        opening: None,
        default_species: Some("apex.tree.deciduous".into()),
        genus: Some(genus(refs, body)),
        id: "apex.tree".into(),
        display_name: "Tree".into(),
        category: "planting".into(),
        source: ComponentSource::BuiltIn,
        placement: PlacementKind::Point,
        placement_options: PlacementOptions::default(),
        params: vec![
            ParamSpec::text(SPECIES_PARAM, "Species", "apex.tree.deciduous"),
            ParamSpec::length("height", "Height", 6.5)
                .with_range(Some(1.5), Some(18.0))
                .as_type(),
            ParamSpec::length("canopy", "Canopy diameter", 4.5)
                .with_range(Some(0.8), Some(12.0))
                .as_type(),
            ParamSpec::length("trunk", "Trunk diameter", 0.22)
                .with_range(Some(0.05), Some(0.8))
                .as_type(),
            ParamSpec::flag("conifer", "Conifer", false).as_type(),
        ],
        recipe: extrude(Expr::param("canopy"), Expr::param("trunk"), "height"),
        descriptor: Descriptor::new(
            "Tree: a flared trunk that leans, three limbs and an uneven crown of overlapping masses, or a conifer of four offset branch whorls on the same trunk. Plan draws the canopy as a circle. Polygon count stays in the low hundreds.",
        )
        .points("point: one plan point at the trunk")
        .constraint("height, canopy and trunk are metres")
        .example(
            "Deciduous tree",
            json!({"component": "apex.tree", "points": [[0, 0, 0]]}),
        ),
        host_cut: None,
        level_height_params: vec![],
        ifc_entity: Some("IfcGeographicElement".into()),
        joinable: false,
        viewport_edit: false,
        light: None,
    }
}

const POLE: &str = "bollard + ground < 0.5";

/// Source and aim in the genus frame. The pole lens is the underside of the
/// head (local +x, shining down). A bollard and a ground light shine up from
/// the top of the cap. Spread is radians.
fn light_emission() -> LightEmission {
    LightEmission {
        position: [
            ex("if(bollard + ground > 0.5, 0, 0.74)"),
            ex("if(bollard + ground > 0.5, height, height * 0.94 - 0.06)"),
            ex("0"),
        ],
        direction: [ex("0"), ex("if(bollard + ground > 0.5, 1, -1)"), ex("0")],
        spread_angle: ex("if(bollard > 0.5, 2.4, if(ground > 0.5, 1.2, 1.05))"),
        beam_angle: ex("if(bollard > 0.5, 1.4, if(ground > 0.5, 0.6, 0.55))"),
        radius: ex("if(bollard > 0.5, 4, if(ground > 0.5, 2.5, 10))"),
    }
}

/// Luminaire. The head is the source: a pole lens under the arm, a bollard
/// cap, or a path lens. Nothing is drawn on the ground.
pub(crate) fn light() -> ComponentDefinition {
    ComponentDefinition {
        opening: None,
        default_species: Some("apex.light.pole".into()),
        genus: Some(genus(
            vec![
                line_ref(
                    "head-axis",
                    ["0.58", "height * 0.94", "0"],
                    ["0.90", "height * 0.94", "0"],
                ),
                line_ref(
                    "lens-axis",
                    ["0.74", "height * 0.94 - 0.08", "0"],
                    ["0.74", "height * 0.94", "0"],
                ),
            ],
            vec![
                turned(
                    "pole",
                    &[
                        "0",
                        "0",
                        "0.062",
                        "0",
                        "0.062",
                        "0.01",
                        "0.045",
                        "0.02",
                        "0.028",
                        "height * 0.72",
                        "0.022",
                        "height * 0.88",
                        "0.018",
                        "height * 0.905",
                        // The arm leaves here and covers the close, so the shaft
                        // does not finish as a spike beside the bend.
                        "0",
                        "height * 0.912",
                    ],
                    32,
                    "apex.shell",
                    Some(POLE),
                ),
                // A cane: out of the shaft, over the path, down into the head.
                round_tube(
                    "arm",
                    "0.014",
                    &[
                        ["0", "height * 0.90", "0"],
                        ["0.20", "height * 0.98", "0"],
                        ["0.58", "height + 0.01", "0"],
                        ["0.84", "height * 0.94", "0"],
                    ],
                    Some("0.16"),
                    Some(POLE),
                ),
                // Lens-shaped housing spun about the arm's end. The arc's
                // bulge is sagitta / (chord / 2) = 0.048 / 0.16.
                solid(
                    "housing",
                    Shape::Revolve {
                        profile: vec![],
                        on: None,
                        segments: 32,
                        sketch: Some(vec![
                            SketchItem::Line {
                                a: ["0.58".into(), "0".into()],
                                b: ["0.90".into(), "0".into()],
                            },
                            SketchItem::Arc {
                                a: ["0.90".into(), "0".into()],
                                b: ["0.58".into(), "0".into()],
                                bulge: "0.3".into(),
                            },
                        ]),
                        normal: Some(Axis::Y),
                        axis: Some("head-axis".into()),
                        angle: None,
                        smooth: true,
                    },
                    Some("apex.shell"),
                    Some(POLE),
                ),
                // Bright lens under the housing, spun about a vertical axis at
                // the head. Local +x reaches over the path; the lens aims down.
                revolve_about(
                    "head",
                    "lens-axis",
                    Axis::Z,
                    vec![
                        SketchItem::Line {
                            a: ["0.74".into(), "height * 0.94 - 0.06".into()],
                            b: ["0.786".into(), "height * 0.94 - 0.06".into()],
                        },
                        SketchItem::Line {
                            a: ["0.786".into(), "height * 0.94 - 0.06".into()],
                            b: ["0.786".into(), "height * 0.94 - 0.044".into()],
                        },
                        SketchItem::Line {
                            a: ["0.786".into(), "height * 0.94 - 0.044".into()],
                            b: ["0.74".into(), "height * 0.94 - 0.032".into()],
                        },
                        SketchItem::Line {
                            a: ["0.74".into(), "height * 0.94 - 0.032".into()],
                            b: ["0.74".into(), "height * 0.94 - 0.06".into()],
                        },
                    ],
                    28,
                    "apex.emissive",
                    Some(POLE),
                    true,
                ),
                turned(
                    "bollard",
                    &[
                        "0",
                        "0",
                        "0.09",
                        "0",
                        "0.09",
                        "0.012",
                        "0.055",
                        "0.045",
                        "0.046",
                        "height * 0.62",
                        "0.040",
                        "height * 0.74",
                        "0",
                        "height * 0.76",
                    ],
                    32,
                    "apex.shell",
                    Some("bollard > 0.5"),
                ),
                turned(
                    "bollard-cowl",
                    &[
                        "0",
                        "height * 0.70",
                        "0.078",
                        "height * 0.70",
                        "0.086",
                        "height * 0.80",
                        "0.070",
                        "height * 0.90",
                        "0.040",
                        "height * 0.95",
                        "0",
                        "height * 0.95",
                    ],
                    32,
                    "apex.shell",
                    Some("bollard > 0.5"),
                ),
                turned(
                    "bollard-head",
                    &[
                        "0",
                        "height * 0.90",
                        "0.048",
                        "height * 0.90",
                        "0.052",
                        "height * 0.95",
                        "0.028",
                        "height * 0.99",
                        "0",
                        "height",
                    ],
                    32,
                    "apex.emissive",
                    Some("bollard > 0.5"),
                ),
                turned(
                    "ground-body",
                    &[
                        "0",
                        "0",
                        "0.12",
                        "0",
                        "0.12",
                        "0.008",
                        "0.075",
                        "0.010",
                        "0.062",
                        "0.022",
                        "0.062",
                        "height * 0.45",
                        "0",
                        "height * 0.45",
                    ],
                    32,
                    "apex.shell",
                    Some("ground > 0.5"),
                ),
                turned(
                    "ground-lens",
                    &[
                        "0",
                        "height * 0.30",
                        "0.050",
                        "height * 0.30",
                        "0.054",
                        "height * 0.62",
                        "0.030",
                        "height * 0.90",
                        "0",
                        "height",
                    ],
                    32,
                    "apex.emissive",
                    Some("ground > 0.5"),
                ),
            ],
        )),
        id: "apex.light".into(),
        display_name: "Light".into(),
        category: "lighting".into(),
        source: ComponentSource::BuiltIn,
        placement: PlacementKind::Point,
        placement_options: PlacementOptions::default(),
        params: vec![
            ParamSpec::text(SPECIES_PARAM, "Species", "apex.light.pole"),
            ParamSpec::length("height", "Height", 4.5)
                .with_range(Some(0.05), Some(8.0))
                .as_type(),
            ParamSpec::flag("bollard", "Bollard", false).as_type(),
            ParamSpec::flag("ground", "Ground light", false).as_type(),
        ],
        recipe: extrude(Expr::constant(0.2), Expr::constant(0.2), "height"),
        descriptor: Descriptor::new(
            "Luminaire. A pole light is a tapered shaft, a bent arm along local +x and a lens under the head aimed down. A bollard shines up from a domed cap. A ground light is a bezel with a lens aimed up. The bright part is the source. Nothing is drawn on the ground, and the fixture does not illuminate other geometry. Export records the source point and aim on IfcLightFixture.",
        )
        .points("point: one plan point. Rotation yaws the head; local +x reaches over the path.")
        .constraint("height is metres; bollard and ground-light species set their own height")
        .example(
            "Pole light",
            json!({"component": "apex.light", "points": [[0, 0, 0]]}),
        ),
        host_cut: None,
        level_height_params: vec![],
        ifc_entity: Some("IfcLightFixture".into()),
        joinable: false,
        viewport_edit: false,
        light: Some(light_emission()),
    }
}

pub(crate) fn species_list() -> Vec<Species> {
    vec![
        species(
            "apex.bench",
            "apex.bench.with-back",
            "Bench with back",
            ParamMap::new().with("back", ParamValue::Bool(true)),
        ),
        species(
            "apex.bench",
            "apex.bench.backless",
            "Backless bench",
            ParamMap::new().with("back", ParamValue::Bool(false)),
        ),
        species(
            "apex.bench",
            "apex.bench.table",
            "Table",
            ParamMap::new()
                .with("table", ParamValue::Bool(true))
                .with("back", ParamValue::Bool(false))
                .with("height", ParamValue::Length(0.74))
                .with("length", ParamValue::Length(1.5))
                .with("depth", ParamValue::Length(0.8)),
        ),
        species(
            "apex.bench",
            "apex.bench.bin",
            "Litter bin",
            ParamMap::new()
                .with("bin", ParamValue::Bool(true))
                .with("back", ParamValue::Bool(false))
                .with("height", ParamValue::Length(0.95)),
        ),
        species(
            "apex.tree",
            "apex.tree.deciduous",
            "Deciduous tree",
            ParamMap::new(),
        ),
        species(
            "apex.tree",
            "apex.tree.conifer",
            "Conifer",
            ParamMap::new()
                .with("conifer", ParamValue::Bool(true))
                .with("canopy", ParamValue::Length(2.6))
                .with("trunk", ParamValue::Length(0.18)),
        ),
        species(
            "apex.tree",
            "apex.tree.ornamental",
            "Ornamental tree",
            ParamMap::new()
                .with("height", ParamValue::Length(3.4))
                .with("canopy", ParamValue::Length(2.4))
                .with("trunk", ParamValue::Length(0.12)),
        ),
        species(
            "apex.light",
            "apex.light.pole",
            "Pole light",
            ParamMap::new(),
        ),
        species(
            "apex.light",
            "apex.light.bollard",
            "Bollard light",
            ParamMap::new()
                .with("bollard", ParamValue::Bool(true))
                .with("height", ParamValue::Length(0.82)),
        ),
        species(
            "apex.light",
            "apex.light.ground",
            "Ground light",
            ParamMap::new()
                .with("ground", ParamValue::Bool(true))
                .with("height", ParamValue::Length(0.08)),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::ParamValue;
    use crate::placement::Placement;
    use crate::Project;
    use glam::Vec3;

    fn place(component: &str, params: ParamMap) -> apex_geometry::TriangleMesh {
        let mut project = Project::new();
        let id = project
            .create_element(component, Placement::point(Vec3::ZERO), params)
            .unwrap_or_else(|e| panic!("{component}: {e}"));
        project
            .document()
            .get_mesh(id)
            .unwrap_or_else(|| panic!("{component} has no mesh"))
            .clone()
    }

    fn tag_lengths(mesh: &apex_geometry::TriangleMesh) -> Vec<f32> {
        let mut tags = Vec::new();
        for n in mesh.normals.chunks(3) {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let bucket = (len * 2.0).round() / 2.0;
            if tags.iter().all(|t: &f32| (*t - bucket).abs() > 0.05) {
                tags.push(bucket);
            }
        }
        tags.sort_by(|a, b| a.partial_cmp(b).unwrap());
        tags
    }

    fn has_tag(mesh: &apex_geometry::TriangleMesh, tag: f32) -> bool {
        tag_lengths(mesh).iter().any(|t| (*t - tag).abs() < 0.2)
    }

    fn max_y_with_tag(mesh: &apex_geometry::TriangleMesh, tag: f32) -> f32 {
        let mut y = f32::MIN;
        for (i, n) in mesh.normals.chunks(3).enumerate() {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if (len - tag).abs() > 0.3 {
                continue;
            }
            y = y.max(mesh.positions[i * 3 + 1]);
        }
        y
    }

    /// Largest gap between wood-triangle centroids across the seat.
    fn seat_gap(mesh: &apex_geometry::TriangleMesh) -> (usize, f32) {
        let mut zs = Vec::new();
        for tri in mesh.indices.chunks(3) {
            let v = tri[0] as usize;
            let n = &mesh.normals[v * 3..v * 3 + 3];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if (len - 5.0).abs() > 0.3 {
                continue;
            }
            let mut c = [0.0_f32; 3];
            for &index in tri {
                let p = &mesh.positions[index as usize * 3..];
                c[0] += p[0];
                c[1] += p[1];
                c[2] += p[2];
            }
            let y = c[1] / 3.0;
            if !(0.40..0.50).contains(&y) {
                continue;
            }
            zs.push(c[2] / 3.0);
        }
        zs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let gap = zs.windows(2).map(|w| w[1] - w[0]).fold(0.0_f32, f32::max);
        (zs.len(), gap)
    }

    /// Horizontal radius of shell vertices in a height band, about their own
    /// centroid, so a lean does not look like a thicker trunk.
    fn shell_radius(mesh: &apex_geometry::TriangleMesh, y0: f32, y1: f32) -> f32 {
        let mut pts = Vec::new();
        for (i, n) in mesh.normals.chunks(3).enumerate() {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if (len - 7.0).abs() > 0.3 {
                continue;
            }
            let y = mesh.positions[i * 3 + 1];
            if y < y0 || y > y1 {
                continue;
            }
            pts.push([mesh.positions[i * 3], mesh.positions[i * 3 + 2]]);
        }
        if pts.is_empty() {
            return 0.0;
        }
        let (sx, sz) = pts.iter().fold((0.0, 0.0), |a, p| (a.0 + p[0], a.1 + p[1]));
        let (cx, cz) = (sx / pts.len() as f32, sz / pts.len() as f32);
        pts.iter()
            .map(|p| {
                let (dx, dz) = (p[0] - cx, p[1] - cz);
                (dx * dx + dz * dz).sqrt()
            })
            .fold(0.0, f32::max)
    }

    #[test]
    fn park_genera_build_meshes_and_tags() {
        let bench = place("apex.bench", ParamMap::new());
        assert!(
            bench.triangle_count() > 20,
            "bench {}",
            bench.triangle_count()
        );
        assert!(
            has_tag(&bench, 7.0),
            "steel frame {:?}",
            tag_lengths(&bench)
        );
        assert!(has_tag(&bench, 5.0), "wood slats {:?}", tag_lengths(&bench));
        let (blo, _) = bench.aabb().expect("bench aabb");
        assert!(blo[1].abs() < 1e-3, "legs reach the ground {}", blo[1]);
        assert!(
            max_y_with_tag(&bench, 7.0) > 0.8,
            "rear posts should rise to the back"
        );
        let (seat_n, gap) = seat_gap(&bench);
        assert!(seat_n > 8, "seat triangles {seat_n}");
        assert!(gap < 0.04, "missing seat slat, gap {gap}");

        let backless = place(
            "apex.bench",
            ParamMap::new().with("species", ParamValue::Text("apex.bench.backless".into())),
        );
        assert!(
            backless.triangle_count() + 12 < bench.triangle_count(),
            "backless {} vs with-back {}",
            backless.triangle_count(),
            bench.triangle_count()
        );
        let (lo, hi) = backless.aabb().expect("backless aabb");
        assert!(lo[1].abs() < 1e-3, "backless feet {}", lo[1]);
        assert!(hi[1] < 0.5, "backless should stop at the seat {}", hi[1]);
        let (n, gap) = seat_gap(&backless);
        assert!(n > 8 && gap < 0.04, "backless seat {n} gap {gap}");

        let table = place(
            "apex.bench",
            ParamMap::new().with("species", ParamValue::Text("apex.bench.table".into())),
        );
        let (tlo, thi) = table.aabb().expect("table aabb");
        assert!(tlo[1].abs() < 1e-3, "table feet {}", tlo[1]);
        assert!((thi[1] - 0.74).abs() < 0.05, "table height {}", thi[1]);
        assert!(has_tag(&table, 7.0), "table legs {:?}", tag_lengths(&table));

        let deciduous = place("apex.tree", ParamMap::new());
        assert!(deciduous.triangle_count() > 80);
        assert!(
            deciduous.triangle_count() < 2000,
            "deciduous {}",
            deciduous.triangle_count()
        );
        assert!(
            has_tag(&deciduous, 7.0),
            "bark {:?}",
            tag_lengths(&deciduous)
        );
        assert!(
            has_tag(&deciduous, 5.0),
            "foliage {:?}",
            tag_lengths(&deciduous)
        );
        let (dec_lo, dec_hi) = deciduous.aabb().expect("tree aabb");
        let dec_width = dec_hi[0] - dec_lo[0];
        assert!((dec_hi[1] - 6.5).abs() < 0.15, "tree height {}", dec_hi[1]);
        // Below the limbs, so a branch does not look like a thick trunk.
        let base = shell_radius(&deciduous, 0.0, 0.04);
        let mid = shell_radius(&deciduous, 1.15, 1.55);
        assert!(
            base > mid * 1.25,
            "trunk should flare: base {base} mid {mid}"
        );
        let reach = shell_radius(&deciduous, 3.5, 5.0);
        assert!(reach > 0.8, "limbs should leave the trunk, reach {reach}");

        let conifer = place(
            "apex.tree",
            ParamMap::new().with("species", ParamValue::Text("apex.tree.conifer".into())),
        );
        let (con_lo, con_hi) = conifer.aabb().expect("conifer aabb");
        let con_width = con_hi[0] - con_lo[0];
        assert!(
            con_width < dec_width * 0.75,
            "conifer {con_width} should be narrower than deciduous {dec_width}"
        );
        assert!(has_tag(&conifer, 5.0));
        assert!(has_tag(&conifer, 7.0));
        assert!(con_hi[1] > 6.0, "conifer height {}", con_hi[1]);
        // Four whorls, not one turned shape: foliage in the lower and upper crown.
        assert!(shell_or_foliage_in(&conifer, 2.0, 3.5));
        assert!(shell_or_foliage_in(&conifer, 6.5, 9.5));

        let ornamental = place(
            "apex.tree",
            ParamMap::new().with("species", ParamValue::Text("apex.tree.ornamental".into())),
        );
        let (_, ohi) = ornamental.aabb().expect("ornamental");
        assert!(ohi[1] < 4.0 && ohi[1] > 2.5, "ornamental height {}", ohi[1]);
        assert!(has_tag(&ornamental, 5.0));

        let pole = place("apex.light", ParamMap::new());
        let (plo, phi) = pole.aabb().expect("pole aabb");
        assert!(phi[1] > 4.0, "pole height {}", phi[1]);
        assert!(
            phi[0] < 1.0 && plo[0] > -0.2,
            "no ground disc {:?} {:?}",
            plo,
            phi
        );
        assert!(has_tag(&pole, 4.0), "head {:?}", tag_lengths(&pole));
        assert!(!has_tag(&pole, 6.0), "glow pool {:?}", tag_lengths(&pole));

        let bollard = place(
            "apex.light",
            ParamMap::new().with("species", ParamValue::Text("apex.light.bollard".into())),
        );
        let (blo, bhi) = bollard.aabb().expect("bollard aabb");
        assert!(bhi[1] < 1.2 && bhi[1] > 0.7, "bollard height {}", bhi[1]);
        assert!(blo[0] > -0.2 && bhi[0] < 0.2, "bollard has no pool");
        assert!(has_tag(&bollard, 4.0));
        assert!(!has_tag(&bollard, 6.0));

        let ground = place(
            "apex.light",
            ParamMap::new().with("species", ParamValue::Text("apex.light.ground".into())),
        );
        let (glo, ghi) = ground.aabb().expect("ground aabb");
        assert!(ghi[1] < 0.25, "ground light height {}", ghi[1]);
        assert!(glo[0] > -0.2 && ghi[0] < 0.2, "ground light has no pool");
        assert!(has_tag(&ground, 4.0));
        assert!(!has_tag(&ground, 6.0));
    }

    fn shell_or_foliage_in(mesh: &apex_geometry::TriangleMesh, y0: f32, y1: f32) -> bool {
        mesh.positions.chunks(3).any(|p| {
            let y = p[1];
            y >= y0 && y <= y1
        })
    }

    #[test]
    fn light_emission_follows_the_head() {
        let reg = crate::ComponentRegistry::with_builtins();
        let def = reg.get("apex.light").expect("light");
        let emission = def.light.as_ref().expect("emission");
        let eval = |species: &str| {
            let raw = ParamMap::new().with("species", ParamValue::Text(species.into()));
            let params = reg.eval_params("apex.light", &reg.typed_params("apex.light", &raw));
            emission.evaluate(&params.expect("params")).expect("eval")
        };
        let pole = eval("apex.light.pole");
        assert!((pole.position[0] - 0.74).abs() < 1e-6);
        // Lens underside: head axis at 0.94·height, 60 mm below it.
        assert!((pole.position[1] - (4.5 * 0.94 - 0.06)).abs() < 1e-6);
        assert!(
            (pole.direction[1] + 1.0).abs() < 1e-6,
            "{:?}",
            pole.direction
        );
        assert!(pole.spread_angle > pole.beam_angle);

        let bollard = eval("apex.light.bollard");
        assert!(bollard.position[0].abs() < 1e-6);
        assert!((bollard.position[1] - 0.82).abs() < 1e-6);
        assert!((bollard.direction[1] - 1.0).abs() < 1e-6);
        assert!(bollard.spread_angle > 2.0, "bollard spreads around");

        let ground = eval("apex.light.ground");
        assert!((ground.position[1] - 0.08).abs() < 1e-6);
        assert!((ground.direction[1] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_bench_edit_stays_local() {
        let mut project = Project::new();
        let id = project
            .create_element("apex.bench", Placement::point(Vec3::ZERO), ParamMap::new())
            .expect("bench");
        let start = std::time::Instant::now();
        project
            .update_element(
                id,
                Some(ParamMap::new().with("length", ParamValue::Length(2.1))),
                None,
                true,
            )
            .expect("edit");
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        assert!(ms < 50.0, "bench edit took {ms:.2} ms");
        let mesh = project.document().get_mesh(id).expect("mesh");
        let (lo, hi) = mesh.aabb().expect("aabb");
        // Seat slats stop 30 mm short of each end of `length`.
        assert!(
            (hi[0] - lo[0] - 2.04).abs() < 0.05,
            "length {}",
            hi[0] - lo[0]
        );
    }
}
