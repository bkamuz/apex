//! Point genera for a landscape: a bench, a tree, a luminaire.
//!
//! Style is a species (type-bound bools and `visible` formulas). Dimensions
//! a sample varies per instance — bench length, tree height, pole height —
//! stay off the species, because species values overwrite the instance.
//!
//! Materials `apex.wood`, `apex.foliage`, `apex.emissive` and `apex.glow`
//! scale normals (see [`crate::genus::render_normal_tag`]). The viewport
//! reads that tag; there is no lighting engine.

use crate::component::{
    ComponentDefinition, ComponentSource, FrameSource, GeometryRecipe, PlacementOptions,
    ProfileSpec,
};
use crate::descriptor::Descriptor;
use crate::expr::Expr;
use crate::genus::{Species, SPECIES_PARAM};
use crate::genus_body::{BodyItem, BodyKind, GenusDef, Shape};
use crate::param::{ParamMap, ParamSpec, ParamValue};
use crate::placement::PlacementKind;
use serde_json::json;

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

fn cuboid(min: [&str; 3], max: [&str; 3]) -> Shape {
    Shape::Box {
        min: [min[0].into(), min[1].into(), min[2].into()],
        max: [max[0].into(), max[1].into(), max[2].into()],
    }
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
    }
}

fn point_genus(body: Vec<BodyItem>) -> GenusDef {
    GenusDef {
        extends: None,
        placement: None,
        refs: vec![],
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

const SEAT: &str = "table + bin < 0.5";
const BACK: &str = "back > 0.5 and table + bin < 0.5";

/// Modern park bench: steel frame, wood slats. Species drop the back, or
/// swap the body for a table or a litter bin.
pub(crate) fn bench() -> ComponentDefinition {
    let seat = |id: &str, z0: &str, z1: &str| {
        solid(
            id,
            cuboid(
                ["-length / 2 + 0.08", "height - 0.04", z0],
                ["length / 2 - 0.08", "height", z1],
            ),
            Some("apex.wood"),
            Some(SEAT),
        )
    };
    let back = |id: &str, y0: &str, y1: &str| {
        solid(
            id,
            cuboid(
                ["-length / 2 + 0.1", y0, "-depth / 2 - 0.015"],
                ["length / 2 - 0.1", y1, "-depth / 2 + 0.02"],
            ),
            Some("apex.wood"),
            Some(BACK),
        )
    };
    ComponentDefinition {
        opening: None,
        default_species: Some("apex.bench.with-back".into()),
        genus: Some(point_genus(vec![
            solid(
                "leg-l",
                cuboid(
                    ["-length / 2 + 0.05", "0", "-depth / 2 + 0.05"],
                    ["-length / 2 + 0.11", "height - 0.02", "depth / 2 - 0.05"],
                ),
                None,
                Some(SEAT),
            ),
            solid(
                "leg-r",
                cuboid(
                    ["length / 2 - 0.11", "0", "-depth / 2 + 0.05"],
                    ["length / 2 - 0.05", "height - 0.02", "depth / 2 - 0.05"],
                ),
                None,
                Some(SEAT),
            ),
            solid(
                "stretcher",
                cuboid(
                    ["-length / 2 + 0.11", "0.06", "-0.015"],
                    ["length / 2 - 0.11", "0.1", "0.015"],
                ),
                None,
                Some(SEAT),
            ),
            seat("slat-0", "-depth / 2 + 0.04", "-depth / 2 + 0.09"),
            seat("slat-1", "-depth / 2 + 0.13", "-depth / 2 + 0.18"),
            seat("slat-2", "depth / 2 - 0.18", "depth / 2 - 0.13"),
            seat("slat-3", "depth / 2 - 0.09", "depth / 2 - 0.04"),
            back("back-0", "height + 0.05", "height + 0.11"),
            back("back-1", "height + 0.15", "height + 0.21"),
            back("back-2", "height + 0.25", "height + 0.4"),
            solid(
                "table-top",
                cuboid(
                    ["-length / 2", "height - 0.04", "-depth / 2"],
                    ["length / 2", "height", "depth / 2"],
                ),
                Some("apex.wood"),
                Some("table > 0.5"),
            ),
            solid(
                "table-leg",
                cuboid(
                    ["-length / 2 + 0.06", "0", "-depth / 2 + 0.06"],
                    ["-length / 2 + 0.12", "height - 0.04", "-depth / 2 + 0.12"],
                ),
                None,
                Some("table > 0.5"),
            ),
            solid(
                "table-leg-b",
                cuboid(
                    ["length / 2 - 0.12", "0", "-depth / 2 + 0.06"],
                    ["length / 2 - 0.06", "height - 0.04", "-depth / 2 + 0.12"],
                ),
                None,
                Some("table > 0.5"),
            ),
            solid(
                "table-leg-c",
                cuboid(
                    ["-length / 2 + 0.06", "0", "depth / 2 - 0.12"],
                    ["-length / 2 + 0.12", "height - 0.04", "depth / 2 - 0.06"],
                ),
                None,
                Some("table > 0.5"),
            ),
            solid(
                "table-leg-d",
                cuboid(
                    ["length / 2 - 0.12", "0", "depth / 2 - 0.12"],
                    ["length / 2 - 0.06", "height - 0.04", "depth / 2 - 0.06"],
                ),
                None,
                Some("table > 0.5"),
            ),
            solid(
                "bin-body",
                cuboid(["-0.2", "0", "-0.2"], ["0.2", "height - 0.06", "0.2"]),
                None,
                Some("bin > 0.5"),
            ),
            solid(
                "bin-lid",
                cuboid(
                    ["-0.23", "height - 0.07", "-0.23"],
                    ["0.23", "height", "0.23"],
                ),
                Some("apex.wood"),
                Some("bin > 0.5"),
            ),
        ])),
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
            "Park bench: a slatted seat on a steel frame, facing local +z. Species choose a back, a backless seat, a table, or a litter bin.",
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
    }
}

/// Stylized tree: a tapered trunk and either a broad canopy or two cones.
pub(crate) fn tree() -> ComponentDefinition {
    ComponentDefinition {
        opening: None,
        default_species: Some("apex.tree.deciduous".into()),
        genus: Some(point_genus(vec![
            solid(
                "trunk",
                revolve(
                    &[
                        "0",
                        "0",
                        "trunk / 2",
                        "0",
                        "trunk / 2 * 0.7",
                        "height * 0.42",
                        "0",
                        "height * 0.42",
                    ],
                    8,
                ),
                None,
                None,
            ),
            solid(
                "canopy",
                revolve(
                    &[
                        "0",
                        "height * 0.28",
                        "canopy / 2 * 0.5",
                        "height * 0.328",
                        "canopy / 2 * 0.866",
                        "height * 0.46",
                        "canopy / 2",
                        "height * 0.64",
                        "canopy / 2 * 0.866",
                        "height * 0.82",
                        "canopy / 2 * 0.5",
                        "height * 0.972",
                        "0",
                        "height",
                    ],
                    8,
                ),
                Some("apex.foliage"),
                Some("conifer < 0.5"),
            ),
            solid(
                "cone-low",
                revolve(
                    &[
                        "0",
                        "height * 0.3",
                        "canopy / 2",
                        "height * 0.34",
                        "0",
                        "height * 0.72",
                    ],
                    8,
                ),
                Some("apex.foliage"),
                Some("conifer > 0.5"),
            ),
            solid(
                "cone-high",
                revolve(
                    &[
                        "0",
                        "height * 0.55",
                        "canopy / 2 * 0.72",
                        "height * 0.58",
                        "0",
                        "height",
                    ],
                    8,
                ),
                Some("apex.foliage"),
                Some("conifer > 0.5"),
            ),
        ])),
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
            "Stylized tree: a trunk and a broad canopy, or a conifer of two cones. Polygon count stays small (about a hundred triangles).",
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
    }
}

const POLE: &str = "bollard + ground < 0.5";

/// Luminaire. The head is emissive and a thin disc under it is a glow pool.
/// Neither casts light; the viewport only draws them bright.
pub(crate) fn light() -> ComponentDefinition {
    ComponentDefinition {
        opening: None,
        default_species: Some("apex.light.pole".into()),
        genus: Some(point_genus(vec![
            solid(
                "pole",
                revolve(
                    &["0", "0", "0.045", "0", "0.045", "height", "0", "height"],
                    8,
                ),
                None,
                Some(POLE),
            ),
            solid(
                "arm",
                cuboid(
                    ["0.02", "height - 0.08", "-0.025"],
                    ["0.62", "height - 0.02", "0.025"],
                ),
                None,
                Some(POLE),
            ),
            solid(
                "head",
                cuboid(
                    ["0.46", "height - 0.2", "-0.11"],
                    ["0.78", "height - 0.05", "0.11"],
                ),
                Some("apex.emissive"),
                Some(POLE),
            ),
            solid(
                "bollard",
                revolve(
                    &[
                        "0",
                        "0",
                        "0.055",
                        "0",
                        "0.055",
                        "height * 0.82",
                        "0",
                        "height * 0.82",
                    ],
                    8,
                ),
                None,
                Some("bollard > 0.5"),
            ),
            solid(
                "bollard-head",
                revolve(
                    &[
                        "0",
                        "height * 0.78",
                        "0.09",
                        "height * 0.78",
                        "0.09",
                        "height",
                        "0",
                        "height",
                    ],
                    8,
                ),
                Some("apex.emissive"),
                Some("bollard > 0.5"),
            ),
            solid(
                "ground-body",
                revolve(
                    &[
                        "0",
                        "0",
                        "0.11",
                        "0",
                        "0.11",
                        "height * 0.55",
                        "0",
                        "height * 0.55",
                    ],
                    8,
                ),
                None,
                Some("ground > 0.5"),
            ),
            solid(
                "ground-lens",
                revolve(
                    &[
                        "0",
                        "height * 0.45",
                        "0.07",
                        "height * 0.45",
                        "0.07",
                        "height",
                        "0",
                        "height",
                    ],
                    8,
                ),
                Some("apex.emissive"),
                Some("ground > 0.5"),
            ),
            // A draped path crust tops out about 120 mm above the terrain,
            // a flat plaza about 50 mm. The pool sits just above the path.
            solid(
                "pool",
                revolve(
                    &[
                        "0",
                        "0.14",
                        "1.55 * (1 - bollard) * (1 - ground) + 0.72 * bollard + 0.42 * ground",
                        "0.14",
                        "1.55 * (1 - bollard) * (1 - ground) + 0.72 * bollard + 0.42 * ground",
                        "0.155",
                        "0",
                        "0.155",
                    ],
                    10,
                ),
                Some("apex.glow"),
                None,
            ),
        ])),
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
            "Luminaire. A pole light is a tall shaft with a head over local +x; a bollard is a low post; a ground light is a path lens. The head is drawn bright, with a soft pool on the ground. It does not illuminate other geometry.",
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

    #[test]
    fn park_genera_build_meshes_and_tags() {
        let bench = place("apex.bench", ParamMap::new());
        assert!(
            bench.triangle_count() > 20,
            "bench {}",
            bench.triangle_count()
        );
        assert!(has_tag(&bench, 1.0), "steel legs {:?}", tag_lengths(&bench));
        assert!(has_tag(&bench, 5.0), "wood slats {:?}", tag_lengths(&bench));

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

        let table = place(
            "apex.bench",
            ParamMap::new().with("species", ParamValue::Text("apex.bench.table".into())),
        );
        let (_, table_hi) = table.aabb().expect("table aabb");
        assert!(
            (table_hi[1] - 0.74).abs() < 0.05,
            "table height {}",
            table_hi[1]
        );

        let deciduous = place("apex.tree", ParamMap::new());
        assert!(deciduous.triangle_count() > 20);
        assert!(has_tag(&deciduous, 1.0));
        assert!(
            has_tag(&deciduous, 5.0),
            "foliage {:?}",
            tag_lengths(&deciduous)
        );
        let (dec_lo, dec_hi) = deciduous.aabb().expect("tree aabb");
        let dec_width = dec_hi[0] - dec_lo[0];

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

        let pole = place("apex.light", ParamMap::new());
        let (_, pole_hi) = pole.aabb().expect("pole aabb");
        assert!(pole_hi[1] > 4.0, "pole height {}", pole_hi[1]);
        assert!(has_tag(&pole, 4.0), "head {:?}", tag_lengths(&pole));
        assert!(has_tag(&pole, 6.0), "pool {:?}", tag_lengths(&pole));

        let bollard = place(
            "apex.light",
            ParamMap::new().with("species", ParamValue::Text("apex.light.bollard".into())),
        );
        let (_, bollard_hi) = bollard.aabb().expect("bollard aabb");
        assert!(
            bollard_hi[1] < 1.2 && bollard_hi[1] > 0.7,
            "bollard height {}",
            bollard_hi[1]
        );
        assert!(has_tag(&bollard, 4.0));
        assert!(has_tag(&bollard, 6.0));

        let ground = place(
            "apex.light",
            ParamMap::new().with("species", ParamValue::Text("apex.light.ground".into())),
        );
        let (_, ground_hi) = ground.aabb().expect("ground aabb");
        assert!(ground_hi[1] < 0.25, "ground light height {}", ground_hi[1]);
        assert!(has_tag(&ground, 4.0));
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
        // Legs sit 50 mm in from each end of `length`.
        assert!(
            (hi[0] - lo[0] - 2.0).abs() < 0.05,
            "length {}",
            hi[0] - lo[0]
        );
    }
}
