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

/// Closed sketch loop through `(x, y)` formula points.
fn loop_sketch(points: &[(String, String)]) -> Vec<SketchItem> {
    (0..points.len())
        .map(|i| {
            let (ax, ay) = &points[i];
            let (bx, by) = &points[(i + 1) % points.len()];
            SketchItem::Line {
                a: [ax.as_str().into(), ay.as_str().into()],
                b: [bx.as_str().into(), by.as_str().into()],
            }
        })
        .collect()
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
        Some(BARK),
        visible,
    )
}

/// Bark and leaves draw soft: no CAD edges, smooth normals
/// (see [`crate::genus::soft_material`]).
const BARK: &str = "apex.bark";
const FOLIAGE: &str = "apex.foliage";

/// Closed plan loop through `(x, z)` points, as symbol segments.
fn plan_loop(points: &[(String, String)]) -> Vec<[F; 4]> {
    (0..points.len())
        .map(|i| {
            let (x0, z0) = &points[i];
            let (x1, z1) = &points[(i + 1) % points.len()];
            [f(x0), f(z0), f(x1), f(z1)]
        })
        .collect()
}

/// Axis-aligned plan rectangle, as a closed symbol.
fn rect_plan(x0: &str, z0: &str, x1: &str, z1: &str) -> Vec<[F; 4]> {
    plan_loop(&[
        (x0.into(), z0.into()),
        (x1.into(), z0.into()),
        (x1.into(), z1.into()),
        (x0.into(), z1.into()),
    ])
}

/// Plan circle of `radius` about `(cx, cz)`.
fn circle_plan(cx: &str, cz: &str, radius: &str, n: usize) -> Vec<[F; 4]> {
    let pts: Vec<_> = (0..n)
        .map(|i| {
            let a = i as f64 * TAU / n as f64;
            (
                format!("({cx}) + ({radius}) * {:.6}", a.cos()),
                format!("({cz}) + ({radius}) * {:.6}", a.sin()),
            )
        })
        .collect();
    plan_loop(&pts)
}

/// Plan reads the symbol, not the projected solid.
fn plan_hidden(body: &mut [BodyItem]) {
    for item in body {
        item.plan = PlanRep::Hidden;
    }
}

fn plan_symbol(body: &mut [BodyItem], id: &str, lines: Vec<[F; 4]>) {
    body.iter_mut()
        .find(|item| item.id == id)
        .unwrap_or_else(|| panic!("plan symbol body {id}"))
        .plan = PlanRep::Symbol { lines };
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

/// Polar point at `radius` (a formula) times `k`, angle `a` radians.
fn polar(radius: &str, k: f64, a: f64) -> (String, String) {
    (
        format!("({radius}) * {:.6}", k * a.cos()),
        format!("({radius}) * {:.6}", k * a.sin()),
    )
}

/// Trunk at the placement point: a small ring.
fn trunk_ring() -> Vec<[F; 4]> {
    let pts: Vec<_> = (0..10)
        .map(|i| polar("trunk / 2", 1.2, i as f64 * TAU / 10.0))
        .collect();
    plan_loop(&pts)
}

/// Deciduous canopy in plan: a cloud of scallops of uneven size between
/// shallow cusps. Every point scales with `canopy`; the widest lobe
/// reaches the canopy radius.
fn cloud_plan() -> PlanRep {
    const LOBES: [f64; 9] = [1.0, 0.86, 0.97, 0.8, 0.94, 0.9, 0.78, 1.0, 0.88];
    const SPAN: [f64; 9] = [1.1, 0.9, 1.2, 0.8, 1.0, 1.15, 0.85, 1.05, 0.95];
    const STEPS: usize = 4;
    let total: f64 = SPAN.iter().sum();
    let mut pts = Vec::new();
    let mut a0 = 0.35;
    for (i, (&bulge, &span)) in LOBES.iter().zip(SPAN.iter()).enumerate() {
        let da = span / total * TAU;
        for k in 0..STEPS {
            let t = k as f64 / STEPS as f64;
            let cusp = if i % 2 == 0 { 0.84 } else { 0.8 };
            let r = cusp + (bulge - cusp) * (std::f64::consts::PI * t).sin();
            pts.push(polar("canopy / 2", r, a0 + da * t));
        }
        a0 += da;
    }
    PlanRep::Symbol {
        lines: plan_loop(&pts).into_iter().chain(trunk_ring()).collect(),
    }
}

/// Conifer canopy in plan: a ragged ring of short branch tips, uneven
/// in length, between shallow notches.
fn ragged_plan() -> PlanRep {
    const TIPS: [f64; 15] = [
        1.0, 0.93, 0.97, 0.9, 1.0, 0.94, 0.88, 0.98, 0.92, 1.0, 0.9, 0.96, 0.93, 0.99, 0.91,
    ];
    let n = TIPS.len();
    let step = TAU / n as f64;
    let mut pts = Vec::new();
    for (i, &tip) in TIPS.iter().enumerate() {
        let a = 0.2 + i as f64 * step;
        pts.push(polar("canopy / 2", tip, a));
        pts.push(polar("canopy / 2", tip * 0.86, a + step * 0.5));
    }
    PlanRep::Symbol {
        lines: plan_loop(&pts).into_iter().chain(trunk_ring()).collect(),
    }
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
    // Bearer centreline. The tube radius is 0.016, so its top meets the
    // underside of the seat slats at `height - 0.026`.
    let knee = "height - 0.042";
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
    // At park zoom the projected tubes read as a few ticks. The symbol
    // draws the seat, and a backed bench adds the back bar behind it.
    plan_hidden(&mut body);
    plan_symbol(
        &mut body,
        "slat-0",
        rect_plan("-(length / 2)", "-(depth / 2)", "length / 2", "depth / 2"),
    );
    plan_symbol(
        &mut body,
        "back-0",
        rect_plan(
            "-(length / 2 - 0.04)",
            "-(depth / 2 + 0.07)",
            "length / 2 - 0.04",
            "-(depth / 2 - 0.01)",
        ),
    );
    plan_symbol(
        &mut body,
        "table-top",
        rect_plan("-(length / 2)", "-(depth / 2)", "length / 2", "depth / 2"),
    );
    plan_symbol(&mut body, "bin-body", circle_plan("0", "0", "0.22", 16));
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
        Some(BARK),
        None,
    );
    // Plan draws the trunk ring with the canopy symbol (on the crown), so
    // the flare itself stays out of plan.
    flare.plan = PlanRep::Hidden;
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

/// One rounded mass of leaves: an ellipsoid turned about a vertical axis at
/// `(cx, cz)`, from `y0` to `y1`, `r` wide. The widest ring sits a little
/// below the middle, so a mass looks heavier at the bottom.
#[allow(clippy::too_many_arguments)]
fn leaf_mass(
    refs: &mut Vec<RefGeom>,
    body: &mut Vec<BodyItem>,
    id: &str,
    at: [&str; 2],
    span: [&str; 2],
    r: &str,
    segments: u32,
    visible: &str,
) -> usize {
    const RINGS: usize = 5;
    let [cx, cz] = at;
    let [y0, y1] = span;
    let axis = format!("{id}-axis");
    refs.push(line_ref(&axis, [cx, y0, cz], [cx, y1, cz]));
    let waist = 0.42;
    let mut ring: Vec<(String, String)> = Vec::new();
    for k in 0..=RINGS {
        let th = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * k as f64 / RINGS as f64;
        let (x, y) = (th.cos(), th.sin());
        // Below the waist the half-height is `waist`, above it `1 - waist`.
        let h = if y < 0.0 { waist } else { 1.0 - waist };
        ring.push((
            format!("({cx}) + ({r}) * {:.6}", x.max(0.0)),
            format!("({y0}) + (({y1}) - ({y0})) * {:.6}", waist + h * y),
        ));
    }
    let sketch = loop_sketch(&ring);
    body.push(revolve_about(
        id,
        &axis,
        Axis::Z,
        sketch,
        segments,
        FOLIAGE,
        Some(visible),
        false,
    ));
    body.len() - 1
}

/// Broad crown: overlapping leaf masses of different size and height, so
/// the outline is lumpy from every side. `(cx, cz, y0, y1, r, segments)`
/// as fractions of canopy (x, z, r) and height (y).
const BROAD_MASSES: [(f64, f64, f64, f64, f64, u32); 7] = [
    (0.0, 0.0, 0.47, 1.0, 0.31, 9),
    (0.22, 0.07, 0.52, 0.86, 0.25, 8),
    (-0.21, -0.09, 0.5, 0.84, 0.26, 8),
    (0.04, -0.24, 0.56, 0.9, 0.23, 7),
    (-0.08, 0.23, 0.55, 0.88, 0.24, 7),
    (0.16, -0.12, 0.68, 0.97, 0.2, 7),
    (-0.15, 0.1, 0.66, 0.95, 0.19, 7),
];

/// Conifer side masses that break the turned crown's symmetry.
const CONIFER_MASSES: [(f64, f64, f64, f64, f64, u32); 3] = [
    (0.25, 0.06, 0.36, 0.56, 0.15, 7),
    (-0.12, -0.24, 0.5, 0.7, 0.13, 7),
    (-0.2, 0.16, 0.26, 0.44, 0.16, 7),
];

/// Conifer crown profile `(r, y)`: radius as a fraction of the canopy
/// radius, height as a fraction of `height`. One taper with an uneven
/// edge, not a stack of identical cones.
const CONIFER_PROFILE: [(f64, f64); 14] = [
    (0.0, 0.16),
    (0.7, 0.18),
    (0.98, 0.24),
    (0.92, 0.31),
    (0.84, 0.36),
    (0.8, 0.41),
    (0.66, 0.49),
    (0.62, 0.54),
    (0.5, 0.61),
    (0.44, 0.67),
    (0.32, 0.75),
    (0.24, 0.83),
    (0.12, 0.92),
    (0.0, 1.0),
];

fn masses(
    refs: &mut Vec<RefGeom>,
    body: &mut Vec<BodyItem>,
    prefix: &str,
    list: &[(f64, f64, f64, f64, f64, u32)],
    visible: &str,
) -> usize {
    let mut first = usize::MAX;
    for (i, &(cx, cz, y0, y1, r, seg)) in list.iter().enumerate() {
        let at = leaf_mass(
            refs,
            body,
            &format!("{prefix}-{i}"),
            [&format!("canopy * {cx}"), &format!("canopy * {cz}")],
            [&format!("height * {y0}"), &format!("height * {y1}")],
            &format!("canopy * {r}"),
            seg,
            visible,
        );
        first = first.min(at);
    }
    first
}

/// A tree: flared leaning trunk, a few limbs, and a crown of overlapping
/// leaf masses. A conifer is the same trunk under one tapering crown with
/// an uneven edge. Leaves and bark have no CAD edges (soft materials).
pub(crate) fn tree() -> ComponentDefinition {
    let mut refs = Vec::new();
    let mut body = Vec::new();
    trunk(&mut body);
    broad_limbs(&mut body);
    let crown = masses(&mut refs, &mut body, "crown", &BROAD_MASSES, BROAD);
    body[crown].plan = cloud_plan();
    let axis = "conifer-axis";
    refs.push(line_ref(
        axis,
        ["canopy * 0.01", "0", "-canopy * 0.01"],
        ["canopy * 0.01", "height", "-canopy * 0.01"],
    ));
    let profile: Vec<(String, String)> = CONIFER_PROFILE
        .iter()
        .map(|&(r, y)| {
            (
                format!("canopy * 0.01 + canopy / 2 * {r}"),
                format!("height * {y}"),
            )
        })
        .collect();
    let mut conifer = revolve_about(
        "conifer-crown",
        axis,
        Axis::Z,
        loop_sketch(&profile),
        11,
        FOLIAGE,
        Some(CONIFER),
        false,
    );
    conifer.plan = ragged_plan();
    body.push(conifer);
    masses(
        &mut refs,
        &mut body,
        "conifer-side",
        &CONIFER_MASSES,
        CONIFER,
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
            "Tree: a flared trunk that leans, three limbs and a crown of overlapping leaf masses, or a conifer: one tapering crown with an uneven edge on the same trunk. Leaves and bark have no CAD edges. Plan draws an irregular canopy cloud (ragged for a conifer) and a small trunk ring. Polygon count stays in the hundreds.",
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
    let refs = vec![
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
    ];
    let mut body = vec![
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
    ];
    // Shaft, arm and lamp head, so a pole reads as a light rather than a dot.
    plan_hidden(&mut body);
    let mut pole = circle_plan("0", "0", "0.09", 12);
    pole.push([f("0"), f("0"), f("0.58"), f("0")]);
    pole.extend(rect_plan("0.58", "-0.10", "0.92", "0.10"));
    plan_symbol(&mut body, "pole", pole);
    plan_symbol(&mut body, "bollard", circle_plan("0", "0", "0.11", 12));
    let mut ground = circle_plan("0", "0", "0.13", 12);
    ground.extend(circle_plan("0", "0", "0.05", 10));
    plan_symbol(&mut body, "ground-body", ground);
    ComponentDefinition {
        opening: None,
        default_species: Some("apex.light.pole".into()),
        genus: Some(genus(refs, body)),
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

    /// Gap between the bearer top and the underside of the seat slats.
    fn seat_contact(mesh: &apex_geometry::TriangleMesh) -> f32 {
        let mut bearer_top = f32::MIN;
        let mut slat_bottom = f32::MAX;
        for (i, n) in mesh.normals.chunks(3).enumerate() {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let y = mesh.positions[i * 3 + 1];
            if (len - 7.0).abs() < 0.3 && (0.30..0.44).contains(&y) {
                bearer_top = bearer_top.max(y);
            }
            if (len - 5.0).abs() < 0.3 && (0.40..0.46).contains(&y) {
                slat_bottom = slat_bottom.min(y);
            }
        }
        slat_bottom - bearer_top
    }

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
        let contact = seat_contact(&bench);
        assert!(
            contact < 0.003,
            "seat slats float {contact} m above the bearer"
        );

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
        // One taper from the lower crown to the tip.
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

    fn tree_with(params: ParamMap) -> (Project, crate::ElementId) {
        let mut project = Project::new();
        let id = project
            .create_element(
                "apex.tree",
                Placement::point(Vec3::new(3.0, 0.0, -2.0)),
                params,
            )
            .expect("tree");
        (project, id)
    }

    #[test]
    fn tree_leaves_and_bark_have_no_mesh_lines() {
        for species in [
            "apex.tree.deciduous",
            "apex.tree.conifer",
            "apex.tree.ornamental",
        ] {
            let tree = place(
                "apex.tree",
                ParamMap::new().with("species", ParamValue::Text(species.into())),
            );
            // No black line on every facet of the crown or the trunk.
            assert_eq!(tree.edge_count(), 0, "{species} edges");
            assert!(has_tag(&tree, 5.0) && has_tag(&tree, 7.0), "{species}");
            // Smooth: most foliage corners do not carry their flat face normal.
            let (mut soft, mut all) = (0, 0);
            for t in tree.indices.chunks(3) {
                let n = |i: u32| {
                    let k = i as usize * 3;
                    Vec3::from_slice(&tree.normals[k..k + 3])
                };
                if (n(t[0]).length() - 5.0).abs() > 0.3 {
                    continue;
                }
                all += 1;
                if n(t[0]).normalize().dot(n(t[1]).normalize()) < 0.9999 {
                    soft += 1;
                }
            }
            assert!(
                soft * 2 > all,
                "{species}: {soft} of {all} foliage faces shaded smooth"
            );
        }
        // Other park genera keep their outlines.
        assert!(place("apex.bench", ParamMap::new()).edge_count() > 20);
        assert!(place("apex.light", ParamMap::new()).edge_count() > 8);
    }

    #[test]
    fn tree_triangle_budget() {
        for species in ["apex.tree.deciduous", "apex.tree.conifer"] {
            let tree = place(
                "apex.tree",
                ParamMap::new().with("species", ParamValue::Text(species.into())),
            );
            assert!(
                (200..900).contains(&tree.triangle_count()),
                "{species} {}",
                tree.triangle_count()
            );
        }
    }

    /// Plan symbol of one tree as radii from the trunk: (segment start, end).
    fn plan_radii(params: ParamMap) -> Vec<(f32, f32)> {
        let (project, _) = tree_with(params);
        let centre = Vec3::new(3.0, 0.0, -2.0);
        let r = |p: Vec3| Vec3::new(p.x - centre.x, 0.0, p.z - centre.z).length();
        crate::opening_plan_symbols(&project, None)
            .chunks(2)
            .map(|s| (r(s[0]), r(s[1])))
            .collect()
    }

    #[test]
    fn tree_plan_is_a_cloud_and_a_trunk_ring_without_spokes() {
        for (species, canopy, trunk) in [
            ("apex.tree.deciduous", 4.5_f32, 0.22_f32),
            ("apex.tree.deciduous", 7.0, 0.3),
            ("apex.tree.conifer", 2.6, 0.18),
        ] {
            let mut params = ParamMap::new().with("species", ParamValue::Text(species.into()));
            if species.ends_with("deciduous") {
                params = params
                    .with("canopy", ParamValue::Length(canopy as f64))
                    .with("trunk", ParamValue::Length(trunk as f64));
            }
            let radii = plan_radii(params);
            assert!(radii.len() > 30, "{species} {}", radii.len());
            let half = canopy / 2.0;
            let ring = trunk / 2.0 * 1.2 + 1e-3;
            let mut outer = Vec::new();
            for &(a, b) in &radii {
                let trunk_seg = a <= ring && b <= ring;
                let canopy_seg =
                    a > half * 0.7 && b > half * 0.7 && a <= half + 1e-3 && b <= half + 1e-3;
                // A spoke would run from the trunk out to the canopy.
                assert!(trunk_seg || canopy_seg, "{species}: segment {a}..{b}");
                if canopy_seg {
                    outer.push(a);
                }
            }
            assert!(
                radii.iter().any(|&(a, _)| a <= ring),
                "{species}: trunk ring"
            );
            let max = outer.iter().cloned().fold(0.0, f32::max);
            let min = outer.iter().cloned().fold(f32::MAX, f32::min);
            assert!(
                (max - half).abs() < 0.02 * half,
                "{species}: scales with canopy {max}"
            );
            // Irregular, not a regular polygon.
            assert!(max - min > 0.1 * half, "{species}: {min}..{max}");
        }
    }

    #[test]
    fn tree_plan_symbols_are_grouped_by_their_element() {
        let mut project = Project::new();
        let place_at = |project: &mut Project, x: f32| {
            project
                .create_element(
                    "apex.tree",
                    Placement::point(Vec3::new(x, 0.0, 0.0)),
                    ParamMap::new(),
                )
                .expect("tree")
        };
        let (a, b) = (place_at(&mut project, 0.0), place_at(&mut project, 20.0));
        let bench = project
            .create_element(
                "apex.bench",
                Placement::point(Vec3::new(10.0, 0.0, 0.0)),
                ParamMap::new(),
            )
            .expect("bench");
        let groups = crate::plan_symbols_by_element(&project, None);
        let ids: Vec<_> = groups.iter().map(|(id, _)| *id).collect();
        assert!(ids.contains(&a) && ids.contains(&b), "{ids:?}");
        assert!(ids.contains(&bench), "a bench draws a plan symbol");
        for (id, points) in &groups {
            assert!(points.len() % 2 == 0);
            if *id == bench {
                assert!(points.iter().all(|p| (p.x - 10.0).abs() < 1.2));
                continue;
            }
            let x = if *id == a { 0.0 } else { 20.0 };
            assert!(points.len() > 60);
            assert!(
                points.iter().all(|p| (p.x - x).abs() < 3.0),
                "symbol stays on its tree"
            );
        }
        // Flat list is the same segments in the same order.
        let flat: Vec<_> = groups.into_iter().flat_map(|(_, p)| p).collect();
        assert_eq!(flat, crate::opening_plan_symbols(&project, None));
    }

    fn symbol_points(component: &str, species: &str) -> Vec<glam::Vec3> {
        let mut project = Project::new();
        project
            .create_element(
                component,
                Placement::point(Vec3::ZERO),
                ParamMap::new().with("species", ParamValue::Text(species.into())),
            )
            .expect(component);
        crate::opening_plan_symbols(&project, None)
    }

    #[test]
    fn bench_plan_shows_the_seat_and_a_backed_bench_shows_the_back() {
        let seat = symbol_points("apex.bench", "apex.bench.backless");
        assert!(seat.len() >= 8, "seat {}", seat.len());
        let z_min = seat.iter().map(|p| p.z).fold(f32::MAX, f32::min);
        let z_max = seat.iter().map(|p| p.z).fold(f32::MIN, f32::max);
        assert!(z_max - z_min > 0.35, "seat depth {}", z_max - z_min);
        assert!(z_min > -0.30, "backless seat stays on the bench {z_min}");

        let backed = symbol_points("apex.bench", "apex.bench.with-back");
        let back_z = backed.iter().map(|p| p.z).fold(f32::MAX, f32::min);
        assert!(
            back_z < z_min - 0.02,
            "back sits behind the seat {back_z} vs {z_min}"
        );
    }

    #[test]
    fn pole_plan_shows_the_shaft_the_arm_and_the_lamp_head() {
        let pts = symbol_points("apex.light", "apex.light.pole");
        assert!(pts.iter().any(|p| p.x.abs() < 0.12 && p.z.abs() < 0.12));
        let head = pts.iter().filter(|p| p.x > 0.55).count();
        assert!(head >= 4, "lamp head points {head}");
        assert!(pts
            .iter()
            .any(|p| (p.x - 0.58).abs() < 1e-3 && p.z.abs() < 1e-3));
    }
}
