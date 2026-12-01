//! Terrain-draped site surfaces.
//!
//! A soft yard surface (lawn, path, gravel) keeps a 2D plan outline and
//! builds its solid by clipping that outline against the terrain
//! triangulation, then lifting a thin crust so it does not z-fight the
//! ground. Hard surfaces stay flat unless the placement mode says otherwise.
//!
//! The terrain top and the finished crust are cached by the inputs that
//! affect them. An edit that does not change the terrain or the surface
//! does not re-drape; a terrain edit rebuilds only the draped surfaces on
//! that level. Contour lines on a covering use that terrain's interval and
//! are part of the cache key, so changing the interval redraws the lines
//! without rebuilding the terrain triangulation.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use apex_geometry::{
    drape_polygon, ContourLines, DrapedPatch, SurfaceMesh, TerrainFacet, TriangleMesh,
};

use crate::element::{Element, ElementId};
use crate::param::ParamValue;
use crate::placement::PlacementKind;
use crate::registry::default_site_placement_mode;

use super::Project;

/// Metres the crust sits above the terrain so the two surfaces do not z-fight.
pub(crate) const DRAPE_CLEARANCE: f64 = 0.02;
/// Thinnest crust. A zero thickness would be coplanar with the clearance plane.
pub(crate) const DRAPE_MIN_THICKNESS: f64 = 0.02;

/// Extra lift for a path or gravel area so it rests on a lawn crust instead
/// of occupying the same sheet of triangles.
const PATH_ON_LAWN: f64 = 0.06;

#[derive(Default)]
pub(crate) struct DrapeCache {
    /// Terrain id → (input fingerprint, drawn top).
    tops: HashMap<ElementId, (u64, Arc<SurfaceMesh>)>,
    /// Combined terrain fingerprint → facets used for clipping.
    covers: HashMap<u64, Arc<Vec<TerrainFacet>>>,
    /// Surface id → (shell fingerprint, mesh).
    shells: HashMap<ElementId, (u64, TriangleMesh)>,
    /// Site line id → uncut mesh plus the seated centreline a gate reads.
    /// Rebuilt only when the cover, the path, or the params change.
    pub(super) lines: HashMap<ElementId, CachedSiteLine>,
}

/// Cached site line. `polyline` is the seated centreline (one point per post
/// when each object sits on the terrain). `stones` replaces it for a
/// segmented profile.
#[derive(Clone)]
pub(super) struct CachedSiteLine {
    pub key: u64,
    pub mesh: TriangleMesh,
    pub polyline: Vec<[f64; 3]>,
    pub stones: Option<Vec<[[f64; 3]; 2]>>,
}

impl Project {
    pub(super) fn drape_cache(&self) -> std::sync::MutexGuard<'_, DrapeCache> {
        self.drape_cache.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `draped` or `flat`. A missing value follows the surface kind: lawn,
    /// path and gravel drape; paving and driveway stay flat.
    pub(crate) fn site_placement_mode<'a>(&self, element: &'a Element) -> &'a str {
        match element.params.text("placement_mode") {
            Some("flat") => "flat",
            Some("draped") => "draped",
            _ => default_site_placement_mode(element.params.text("surface_kind").unwrap_or("lawn")),
        }
    }

    /// Fill `placement_mode` from the surface kind when a snapshot or a new
    /// element has not chosen one yet.
    pub(crate) fn migrate_site_placement(&self, element: &mut Element) {
        if !self.declares_placement_mode(&element.component_id) {
            return;
        }
        if element.params.text("placement_mode").is_some() {
            return;
        }
        let kind = element.params.text("surface_kind").unwrap_or("lawn");
        element.params.set(
            "placement_mode",
            ParamValue::Choice(default_site_placement_mode(kind).to_string()),
        );
    }

    fn declares_placement_mode(&self, component_id: &str) -> bool {
        self.registry
            .get(component_id)
            .is_some_and(|d| d.params.iter().any(|p| p.id == "placement_mode"))
    }

    fn site_wants_drape(&self, element: &Element) -> bool {
        self.declares_placement_mode(&element.component_id)
            && self.site_placement_mode(element) == "draped"
            && self
                .registry
                .get(&element.component_id)
                .is_some_and(|d| d.placement == PlacementKind::Polyline)
    }

    /// Draped surfaces on the same level as a terrain element. A terrain edit
    /// rebuilds these and nothing else.
    pub(crate) fn drape_dependents(&self, element: &Element) -> Vec<ElementId> {
        if !self.is_topo_element(element) {
            return Vec::new();
        }
        let level = self
            .document
            .effective_level_id(element.id)
            .unwrap_or(element.level_id);
        self.document
            .elements_on_level(level)
            .into_iter()
            .filter(|id| {
                self.document
                    .get_element(*id)
                    .is_some_and(|e| self.site_wants_drape(e) || self.site_is_flat_covering(e))
            })
            .collect()
    }

    /// A level site surface (paving, the arrival plaza) that hides the
    /// terrain under it. It carries the same contour lines, drawn on its
    /// top face, so the relief does not stop at the pad.
    fn site_is_flat_covering(&self, element: &Element) -> bool {
        self.declares_placement_mode(&element.component_id)
            && self.site_placement_mode(element) == "flat"
    }

    /// Finest contour steps among the terrains on this level. One terrain
    /// is the common case and passes its own steps through. Several surveys
    /// share the finest step so every covering still agrees with the lines
    /// those terrains draw.
    fn cover_contour_intervals(&self, element: &Element) -> (f64, f64) {
        let level = self
            .document
            .effective_level_id(element.id)
            .unwrap_or(element.level_id);
        let mut minor = f64::INFINITY;
        let mut major = f64::INFINITY;
        let mut any = false;
        for id in self.document.elements_on_level(level) {
            let Some(terrain) = self.document.get_element(id) else {
                continue;
            };
            if !self.is_topo_element(terrain) {
                continue;
            }
            any = true;
            let (step, heavy) = self.contour_intervals(terrain);
            minor = minor.min(step);
            if heavy > 0.0 {
                major = major.min(heavy);
            }
        }
        if !any {
            return (1.0, 5.0);
        }
        let major = if !major.is_finite() || major + 1e-9 < minor {
            0.0
        } else {
            major
        };
        (minor, major)
    }

    fn plan_ring(element: &Element) -> Option<Vec<[f64; 2]>> {
        let mut anchors = element.placement.anchors();
        if anchors.len() > 3 {
            let (f, l) = (anchors[0], anchors[anchors.len() - 1]);
            if (f - l).length() < 1e-5 {
                anchors.pop();
            }
        }
        if anchors.len() < 3 {
            return None;
        }
        Some(anchors.iter().map(|p| [p.x as f64, p.z as f64]).collect())
    }

    fn clearance_for(kind: &str) -> f64 {
        match kind {
            "path" | "gravel" => DRAPE_CLEARANCE + PATH_ON_LAWN,
            _ => DRAPE_CLEARANCE,
        }
    }

    fn terrain_input_key(&self, element: &Element) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for p in element.placement.anchors() {
            p.x.to_bits().hash(&mut h);
            p.y.to_bits().hash(&mut h);
            p.z.to_bits().hash(&mut h);
        }
        h.write(element.params.text("shape").unwrap_or("").as_bytes());
        let smooth = self
            .registry
            .eval_params(&element.component_id, &element.params)
            .ok()
            .and_then(|p| p.bool("smooth"))
            .unwrap_or(true);
        u8::from(smooth).hash(&mut h);
        h.finish()
    }

    fn cached_topo(&self, element: &Element) -> Option<Arc<SurfaceMesh>> {
        let key = self.terrain_input_key(element);
        if let Some((k, mesh)) = self.drape_cache().tops.get(&element.id) {
            if *k == key {
                return Some(Arc::clone(mesh));
            }
        }
        let shape = self.slab_shape(element)?;
        let (surface, _) = self.surface_for(element, &shape)?;
        let top = self.topo_top(element, &surface)?;
        let mesh = Arc::new(top);
        self.drape_cache()
            .tops
            .insert(element.id, (key, Arc::clone(&mesh)));
        Some(mesh)
    }

    /// Facets of every terrain on the element's level, plus a fingerprint of
    /// those terrains. `None` when the level has no terrain.
    pub(super) fn terrain_cover(&self, element: &Element) -> Option<(u64, Arc<Vec<TerrainFacet>>)> {
        let level = self
            .document
            .effective_level_id(element.id)
            .unwrap_or(element.level_id);
        let mut ids: Vec<ElementId> = self
            .document
            .elements_on_level(level)
            .into_iter()
            .filter(|id| {
                self.document
                    .get_element(*id)
                    .is_some_and(|e| self.is_topo_element(e))
            })
            .collect();
        if ids.is_empty() {
            return None;
        }
        ids.sort();
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let mut tops: Vec<Arc<SurfaceMesh>> = Vec::with_capacity(ids.len());
        for id in &ids {
            let terrain = self.document.get_element(*id)?;
            self.terrain_input_key(terrain).hash(&mut hasher);
            tops.push(self.cached_topo(terrain)?);
        }
        let cover_key = hasher.finish();
        if let Some(hit) = self.drape_cache().covers.get(&cover_key) {
            return Some((cover_key, Arc::clone(hit)));
        }
        let mut facets = Vec::new();
        for top in &tops {
            for t in &top.triangles {
                facets.push(TerrainFacet {
                    p: t.map(|i| top.points[i]),
                });
            }
        }
        let facets = Arc::new(facets);
        let mut cache = self.drape_cache();
        if cache.covers.len() > 4 {
            cache.covers.clear();
        }
        cache.covers.insert(cover_key, Arc::clone(&facets));
        Some((cover_key, facets))
    }

    fn shell_key(input: &ShellIn) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        input.cover.hash(&mut h);
        input.thickness.to_bits().hash(&mut h);
        input.clearance.to_bits().hash(&mut h);
        input.minor.to_bits().hash(&mut h);
        input.major.to_bits().hash(&mut h);
        for p in &input.ring {
            p[0].to_bits().hash(&mut h);
            p[1].to_bits().hash(&mut h);
        }
        h.finish()
    }

    fn shell_inputs(&self, element: &Element) -> Option<ShellIn> {
        if !self.site_wants_drape(element) {
            return None;
        }
        let ring = Self::plan_ring(element)?;
        let params = self
            .registry
            .eval_params(&element.component_id, &element.params)
            .ok()?;
        let thickness = params
            .number("thickness")
            .unwrap_or(0.05)
            .max(DRAPE_MIN_THICKNESS);
        let clearance = Self::clearance_for(params.text("surface_kind").unwrap_or("lawn"));
        let (cover, _) = self.terrain_cover(element)?;
        let (minor, major) = self.cover_contour_intervals(element);
        Some(ShellIn {
            ring,
            thickness,
            clearance,
            cover,
            minor,
            major,
        })
    }

    /// The draped crust, or `None` when the surface is flat or misses every
    /// terrain (the caller keeps the plain extrusion / shaped slab).
    pub(crate) fn draped_site_mesh(&self, element: &Element) -> Option<TriangleMesh> {
        let input = self.shell_inputs(element)?;
        let key = Self::shell_key(&input);
        if let Some((k, mesh)) = self.drape_cache().shells.get(&element.id) {
            if *k == key {
                return Some(mesh.clone());
            }
        }
        let facets = self.terrain_cover(element)?.1;
        if facets.is_empty() {
            return None;
        }
        let patch: DrapedPatch = drape_polygon(&input.ring, &facets)?;
        let mut mesh = patch.crust(input.clearance, input.thickness);
        // Lines sit on the crust top. The patch is the terrain height, so a
        // constant lift keeps each isoline on the surface and in plan with
        // the terrain contour of the same level.
        append_lifted_contours(
            &mut mesh,
            patch.contour_lines(input.minor, input.major),
            input.clearance + input.thickness,
        );
        self.drape_cache()
            .shells
            .insert(element.id, (key, mesh.clone()));
        Some(mesh)
    }

    /// True when the mesh just built is a draped crust (so the exact kernel
    /// must not restitch every terrain facet into its own face).
    pub(crate) fn took_draped_mesh(&self, element: &Element) -> bool {
        let Some(input) = self.shell_inputs(element) else {
            return false;
        };
        let key = Self::shell_key(&input);
        self.drape_cache()
            .shells
            .get(&element.id)
            .is_some_and(|(k, _)| *k == key)
    }

    /// Draw the terrain's contour lines on a flat covering's top face.
    ///
    /// The pad stays level. The lines are the terrain isolines in plan,
    /// placed on the pad so the covering carries them instead of hiding
    /// the ground. A draped crust already has its lines and is left alone.
    pub(crate) fn stamp_flat_cover_contours(&self, element: &Element, mesh: &mut TriangleMesh) {
        if !self.site_is_flat_covering(element) {
            return;
        }
        let Some(ring) = Self::plan_ring(element) else {
            return;
        };
        let Some((_, facets)) = self.terrain_cover(element) else {
            return;
        };
        if facets.is_empty() {
            return;
        }
        let Some(patch) = drape_polygon(&ring, &facets) else {
            return;
        };
        let (minor, major) = self.cover_contour_intervals(element);
        append_contours_on_cover(mesh, patch.contour_lines(minor, major));
    }
}

fn append_lifted_contours(mesh: &mut TriangleMesh, lines: ContourLines, lift: f64) {
    let f = |p: [f64; 3]| [p[0] as f32, (p[1] + lift) as f32, p[2] as f32];
    for [a, b] in lines.major {
        push_plan_edge(mesh, true, f(a), f(b));
    }
    for [a, b] in lines.minor {
        push_plan_edge(mesh, false, f(a), f(b));
    }
}

fn append_contours_on_cover(mesh: &mut TriangleMesh, lines: ContourLines) {
    let placed = |p: [f64; 3]| -> Option<[f32; 3]> {
        let y = cover_top_at(mesh, p[0], p[2])?;
        Some([p[0] as f32, y as f32, p[2] as f32])
    };
    let mut major = Vec::with_capacity(lines.major.len());
    let mut minor = Vec::with_capacity(lines.minor.len());
    for [a, b] in lines.major {
        if let (Some(a), Some(b)) = (placed(a), placed(b)) {
            major.push([a, b]);
        }
    }
    for [a, b] in lines.minor {
        if let (Some(a), Some(b)) = (placed(a), placed(b)) {
            minor.push([a, b]);
        }
    }
    for [a, b] in major {
        push_plan_edge(mesh, true, a, b);
    }
    for [a, b] in minor {
        push_plan_edge(mesh, false, a, b);
    }
}

fn push_plan_edge(mesh: &mut TriangleMesh, heavy: bool, a: [f32; 3], b: [f32; 3]) {
    if (a[0] - b[0]).abs() < 1e-6 && (a[2] - b[2]).abs() < 1e-6 {
        return;
    }
    if heavy {
        mesh.push_edge(a, b);
    } else {
        mesh.push_minor_edge(a, b);
    }
}

/// Highest mesh face at plan `(x, z)`. A flat pad's top, or the upper skin
/// of a shaped one. Vertical sides have no plan area and drop out.
fn cover_top_at(mesh: &TriangleMesh, x: f64, z: f64) -> Option<f64> {
    let (x, z) = (x as f32, z as f32);
    let mut best: Option<f32> = None;
    for t in mesh.indices.chunks(3) {
        if t.len() < 3 {
            continue;
        }
        let at = |i: u32| {
            let k = i as usize * 3;
            [
                mesh.positions[k],
                mesh.positions[k + 1],
                mesh.positions[k + 2],
            ]
        };
        let p = [at(t[0]), at(t[1]), at(t[2])];
        let area =
            (p[1][0] - p[0][0]) * (p[2][2] - p[0][2]) - (p[1][2] - p[0][2]) * (p[2][0] - p[0][0]);
        if area.abs() < 1e-8 {
            continue;
        }
        let l1 = ((p[1][2] - p[2][2]) * (x - p[2][0]) + (p[2][0] - p[1][0]) * (z - p[2][2])) / area;
        let l2 = ((p[2][2] - p[0][2]) * (x - p[2][0]) + (p[0][0] - p[2][0]) * (z - p[2][2])) / area;
        let l3 = 1.0 - l1 - l2;
        if l1 >= -1e-3 && l2 >= -1e-3 && l3 >= -1e-3 {
            let y = l1 * p[0][1] + l2 * p[1][1] + l3 * p[2][1];
            best = Some(best.map_or(y, |b| b.max(y)));
        }
    }
    best.map(f64::from)
}

/// Inputs that decide a draped crust, including the contour steps so an
/// interval edit misses the cache.
struct ShellIn {
    ring: Vec<[f64; 2]>,
    thickness: f64,
    clearance: f64,
    cover: u64,
    minor: f64,
    major: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::ParamValue;
    use crate::placement::PlacementKind;
    use crate::ParamMap;
    use crate::Project;
    use glam::Vec3;

    fn poly(pts: &[(f32, f32)]) -> crate::placement::Placement {
        let v: Vec<Vec3> = pts.iter().map(|&(x, z)| Vec3::new(x, 0.0, z)).collect();
        PlacementKind::Polyline
            .build(&v, 0.0, &apex_geometry::Frame::horizontal(0.0))
            .unwrap()
    }

    /// Highest top-face height at plan `(x, z)`.
    fn top_at(mesh: &TriangleMesh, x: f32, z: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        for t in mesh.indices.chunks(3) {
            let at = |i: u32| {
                let k = i as usize * 3;
                [
                    mesh.positions[k],
                    mesh.positions[k + 1],
                    mesh.positions[k + 2],
                ]
            };
            let p = [at(t[0]), at(t[1]), at(t[2])];
            let area = (p[1][0] - p[0][0]) * (p[2][2] - p[0][2])
                - (p[1][2] - p[0][2]) * (p[2][0] - p[0][0]);
            if area.abs() < 1e-8 {
                continue;
            }
            let l1 =
                ((p[1][2] - p[2][2]) * (x - p[2][0]) + (p[2][0] - p[1][0]) * (z - p[2][2])) / area;
            let l2 =
                ((p[2][2] - p[0][2]) * (x - p[2][0]) + (p[0][0] - p[2][0]) * (z - p[2][2])) / area;
            let l3 = 1.0 - l1 - l2;
            if l1 >= -1e-3 && l2 >= -1e-3 && l3 >= -1e-3 {
                let y = l1 * p[0][1] + l2 * p[1][1] + l3 * p[2][1];
                best = Some(best.map_or(y, |b| b.max(y)));
            }
        }
        best
    }

    fn sloped(project: &mut Project) -> ElementId {
        let id = project
            .create_element(
                "apex.terrain",
                poly(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]),
                ParamMap::new()
                    .with("bottom_offset", ParamValue::Length(0.2))
                    .with("smooth", ParamValue::Bool(false))
                    .with("contour_interval", ParamValue::Length(5.0)),
            )
            .unwrap();
        project
            .set_slab_shape(
                id,
                &crate::SlabShape {
                    // North edge (z = 10) up 2 m. y = 0.2 * z.
                    z: vec![0.0, 0.0, 2.0, 2.0],
                    points: vec![],
                    creases: vec![],
                },
            )
            .unwrap();
        id
    }

    #[test]
    fn lawn_drapes_on_a_slope_and_paving_stays_flat() {
        let mut project = Project::new();
        sloped(&mut project);
        let lawn = project
            .create_element(
                "apex.site_surface",
                poly(&[(2.0, 2.0), (8.0, 2.0), (8.0, 8.0), (2.0, 8.0)]),
                ParamMap::new()
                    .with("thickness", ParamValue::Length(0.05))
                    .with("surface_kind", ParamValue::Text("lawn".into())),
            )
            .unwrap();
        let lawn_el = project.document().get_element(lawn).unwrap();
        assert_eq!(lawn_el.params.text("placement_mode"), Some("draped"));
        let mesh = project.document().get_mesh(lawn).unwrap();
        let centre = top_at(mesh, 5.0, 5.0).expect("centre");
        let south = top_at(mesh, 5.0, 2.0).expect("south");
        // Terrain y = 0.2*z, crust = clearance + thickness.
        let expect = 0.2 * 5.0 + DRAPE_CLEARANCE + 0.05;
        assert!(
            (centre as f64 - expect).abs() < 2e-2,
            "centre {centre} vs {expect}"
        );
        assert!(
            centre > south + 0.4,
            "draped lawn rises with the slope ({south} → {centre})"
        );
        // Interval 5 m is wider than the 1.2 m of relief under the lawn:
        // no contour, and not a mesh of the facet edges either.
        assert_eq!(mesh.minor_edge_count(), 0);

        let drive = project
            .create_element(
                "apex.site_surface",
                poly(&[(2.0, 2.0), (4.0, 2.0), (4.0, 4.0), (2.0, 4.0)]),
                ParamMap::new()
                    .with("thickness", ParamValue::Length(0.1))
                    .with("surface_kind", ParamValue::Text("driveway".into())),
            )
            .unwrap();
        let drive_el = project.document().get_element(drive).unwrap();
        assert_eq!(drive_el.params.text("placement_mode"), Some("flat"));
        let dmesh = project.document().get_mesh(drive).unwrap();
        let mut ys = Vec::new();
        for p in dmesh.positions.chunks(3) {
            ys.push(p[1]);
        }
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let span = ys.last().unwrap() - ys.first().unwrap();
        assert!(
            (span - 0.1).abs() < 1e-2,
            "flat driveway thickness span {span}"
        );
        let d_centre = top_at(dmesh, 3.0, 3.0).unwrap();
        assert!(
            (d_centre as f64 - expect).abs() > 0.2,
            "flat paving does not follow the slope centre"
        );
    }

    #[test]
    fn an_interior_terrain_point_redrapes_the_lawn() {
        let mut project = Project::new();
        let terrain = project
            .create_element(
                "apex.terrain",
                poly(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]),
                ParamMap::new().with("smooth", ParamValue::Bool(false)),
            )
            .unwrap();
        let lawn = project
            .create_element(
                "apex.site_surface",
                poly(&[(2.0, 2.0), (8.0, 2.0), (8.0, 8.0), (2.0, 8.0)]),
                ParamMap::new().with("surface_kind", ParamValue::Text("path".into())),
            )
            .unwrap();
        let before = top_at(project.document().get_mesh(lawn).unwrap(), 5.0, 5.0).unwrap();
        project
            .set_slab_shape(
                terrain,
                &crate::SlabShape {
                    z: vec![0.0, 0.0, 0.0, 0.0],
                    points: vec![[5.0, 5.0, 1.5]],
                    creases: vec![],
                },
            )
            .unwrap();
        let after = top_at(project.document().get_mesh(lawn).unwrap(), 5.0, 5.0).unwrap();
        // Path default thickness is 0.05; the crust sits on a lawn (extra lift).
        let expect = 1.5 + DRAPE_CLEARANCE + PATH_ON_LAWN + 0.05;
        assert!(
            (after as f64 - expect).abs() < 3e-2,
            "peak {after} vs {expect} (was {before})"
        );
        assert!(
            after > before + 1.0,
            "editing the terrain re-drapes the path ({before} → {after})"
        );
        // Outline only: no edge crosses the interior of the square.
        let mesh = project.document().get_mesh(lawn).unwrap();
        for e in mesh.edges.chunks(6) {
            let vertical = (e[0] - e[3]).abs() < 1e-3 && (e[2] - e[5]).abs() < 1e-3;
            if vertical {
                continue;
            }
            let (mx, mz) = ((e[0] + e[3]) * 0.5, (e[2] + e[5]) * 0.5);
            let on = (mx - 2.0).abs() < 0.05
                || (mx - 8.0).abs() < 0.05
                || (mz - 2.0).abs() < 0.05
                || (mz - 8.0).abs() < 0.05;
            assert!(on, "plan edge left the outline at {mx},{mz}");
        }
    }

    #[test]
    fn an_unrelated_edit_does_not_rebuild_the_draped_mesh() {
        let mut project = Project::new();
        sloped(&mut project);
        let lawn = project
            .create_element(
                "apex.site_surface",
                poly(&[(2.0, 2.0), (8.0, 2.0), (8.0, 8.0), (2.0, 8.0)]),
                ParamMap::new().with("surface_kind", ParamValue::Text("lawn".into())),
            )
            .unwrap();
        let before_mesh = project.document().get_mesh(lawn).unwrap();
        let before = before_mesh.positions.clone();
        let before_edges = before_mesh.edges.clone();
        let before_minor = before_mesh.minor_edges.clone();
        let wall = project
            .create_element(
                "apex.wall",
                crate::placement::Placement::line(
                    Vec3::new(0.0, 0.0, 12.0),
                    Vec3::new(4.0, 0.0, 12.0),
                ),
                ParamMap::new(),
            )
            .unwrap();
        project
            .update_element(
                wall,
                Some(ParamMap::new().with("height", ParamValue::Length(4.0))),
                None,
                true,
            )
            .unwrap();
        let after = project.document().get_mesh(lawn).unwrap();
        assert_eq!(
            before, after.positions,
            "a wall edit must not re-drape the lawn"
        );
        assert_eq!(
            before_edges, after.edges,
            "a wall edit must not redraw contour lines"
        );
        assert_eq!(before_minor, after.minor_edges);
    }

    #[test]
    fn coverings_carry_the_terrain_contour_lines() {
        let mut project = Project::new();
        let terrain = sloped(&mut project);
        project
            .update_element(
                terrain,
                Some(
                    ParamMap::new()
                        .with("contour_interval", ParamValue::Length(0.5))
                        .with("major_contour_interval", ParamValue::Length(1.0)),
                ),
                None,
                true,
            )
            .unwrap();
        let lawn = project
            .create_element(
                "apex.site_surface",
                poly(&[(2.0, 2.0), (8.0, 2.0), (8.0, 8.0), (2.0, 8.0)]),
                ParamMap::new()
                    .with("thickness", ParamValue::Length(0.05))
                    .with("surface_kind", ParamValue::Text("lawn".into())),
            )
            .unwrap();
        let path = project
            .create_element(
                "apex.site_surface",
                poly(&[(2.0, 3.0), (8.0, 3.0), (8.0, 7.0), (2.0, 7.0)]),
                ParamMap::new()
                    .with("thickness", ParamValue::Length(0.05))
                    .with("surface_kind", ParamValue::Text("path".into())),
            )
            .unwrap();
        let plaza = project
            .create_element(
                "apex.site_surface",
                poly(&[(2.0, 2.0), (8.0, 2.0), (8.0, 8.0), (2.0, 8.0)]),
                ParamMap::new()
                    .with("thickness", ParamValue::Length(0.1))
                    .with("surface_kind", ParamValue::Text("paved".into()))
                    .with("placement_mode", ParamValue::Text("flat".into())),
            )
            .unwrap();

        // y = 0.2·z, lawn z = 2..8 → terrain 0.4..1.6. Isolines at 0.5, 1.5
        // (light) and 1.0 (heavy), lifted onto the crust.
        let lift = DRAPE_CLEARANCE + 0.05;
        let lawn_mesh = project.document().get_mesh(lawn).unwrap();
        assert_isoline(lawn_mesh, false, 0.5 + lift);
        assert_isoline(lawn_mesh, false, 1.5 + lift);
        assert_isoline(lawn_mesh, true, 1.0 + lift);
        // The heavy line is the contour, not a triangle edge: it sits on the
        // crust where the terrain is 1.0 (z = 5).
        let heavy = interior_level(lawn_mesh, true, 1.0 + lift);
        let (mx, mz) = midpoint(&heavy[0]);
        let ground = project
            .topo_height_at(project.document().active_level_id().unwrap(), mx, mz, None)
            .unwrap();
        assert!(
            (ground - 1.0).abs() < 2e-2,
            "lawn contour follows the terrain, ground {ground} at {mx},{mz}"
        );
        assert!(
            lawn_mesh.minor_edge_count() + heavy.len() < lawn_mesh.triangle_count(),
            "contours stay sparser than the draped triangulation"
        );

        // A path rests higher, on the same plan curves.
        let path_lift = DRAPE_CLEARANCE + PATH_ON_LAWN + 0.05;
        let path_mesh = project.document().get_mesh(path).unwrap();
        assert_isoline(path_mesh, true, 1.0 + path_lift);
        assert!(
            (path_lift - lift - PATH_ON_LAWN).abs() < 1e-9,
            "path lines sit above the lawn"
        );

        // The plaza is flat. Its triangles stay a level pad; the terrain
        // isolines are drawn on that top, so the pad carries the relief.
        let plaza_mesh = project.document().get_mesh(plaza).unwrap();
        let mut ys: Vec<f32> = plaza_mesh.positions.chunks(3).map(|p| p[1]).collect();
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let span = ys.last().unwrap() - ys.first().unwrap();
        assert!((span - 0.1).abs() < 1e-2, "plaza thickness stays {span}");
        let top = *ys.last().unwrap() as f64;
        assert_isoline(plaza_mesh, false, top);
        assert_isoline(plaza_mesh, true, top);
        // This plane's contours are constant z. A pad diagonal is not.
        let across: Vec<_> = interior_level(plaza_mesh, true, top)
            .into_iter()
            .filter(|[a, b]| (a[2] - b[2]).abs() < 0.05)
            .collect();
        assert!(!across.is_empty(), "plaza is missing the heavy contour");
        let (_, pz) = midpoint(&across[0]);
        assert!(
            (pz - 5.0).abs() < 0.15,
            "plaza heavy line is the 1 m terrain contour, z {pz}"
        );

        // A finer step redraws the covering. An unrelated wall edit does not.
        let before = lawn_mesh.minor_edge_count();
        project
            .update_element(
                terrain,
                Some(ParamMap::new().with("contour_interval", ParamValue::Length(0.25))),
                None,
                true,
            )
            .unwrap();
        let finer = project
            .document()
            .get_mesh(lawn)
            .unwrap()
            .minor_edge_count();
        assert!(
            finer > before,
            "contour interval edit redraws the lawn ({before} → {finer})"
        );
        let held = project
            .document()
            .get_mesh(lawn)
            .unwrap()
            .minor_edges
            .clone();
        let wall = project
            .create_element(
                "apex.wall",
                crate::placement::Placement::line(
                    Vec3::new(0.0, 0.0, 12.0),
                    Vec3::new(4.0, 0.0, 12.0),
                ),
                ParamMap::new(),
            )
            .unwrap();
        project
            .update_element(
                wall,
                Some(ParamMap::new().with("height", ParamValue::Length(4.0))),
                None,
                true,
            )
            .unwrap();
        assert_eq!(
            held,
            project.document().get_mesh(lawn).unwrap().minor_edges,
            "a wall edit must not rebuild covering contours"
        );
    }

    /// Constant-elevation segments in `edges` (heavy) or `minor_edges`.
    fn isolines(mesh: &TriangleMesh, heavy: bool, y: f64) -> Vec<[[f32; 3]; 2]> {
        let buf = if heavy {
            &mesh.edges
        } else {
            &mesh.minor_edges
        };
        buf.chunks(6)
            .filter(|e| e.len() == 6)
            .map(|e| [[e[0], e[1], e[2]], [e[3], e[4], e[5]]])
            .filter(|[a, b]| {
                (f64::from(a[1]) - y).abs() < 2e-2 && (f64::from(b[1]) - y).abs() < 2e-2
            })
            .filter(|[a, b]| (a[0] - b[0]).abs() > 1e-3 || (a[2] - b[2]).abs() > 1e-3)
            .collect()
    }

    fn interior_level(mesh: &TriangleMesh, heavy: bool, y: f64) -> Vec<[[f32; 3]; 2]> {
        isolines(mesh, heavy, y)
            .into_iter()
            .filter(|[a, b]| {
                let (mx, mz) = (
                    (f64::from(a[0] + b[0])) * 0.5,
                    (f64::from(a[2] + b[2])) * 0.5,
                );
                mx > 2.2 && mx < 7.8 && mz > 2.2 && mz < 7.8
            })
            .collect()
    }

    fn midpoint(seg: &[[f32; 3]; 2]) -> (f64, f64) {
        (
            f64::from(seg[0][0] + seg[1][0]) * 0.5,
            f64::from(seg[0][2] + seg[1][2]) * 0.5,
        )
    }

    fn assert_isoline(mesh: &TriangleMesh, heavy: bool, y: f64) {
        let found = interior_level(mesh, heavy, y);
        assert!(
            !found.is_empty(),
            "missing {} contour near {y} (edges {}, minor {})",
            if heavy { "major" } else { "minor" },
            mesh.edge_count(),
            mesh.minor_edge_count()
        );
    }

    #[test]
    fn a_lawn_with_no_terrain_stays_a_flat_extrusion() {
        let mut project = Project::new();
        let lawn = project
            .create_element(
                "apex.site_surface",
                poly(&[(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)]),
                ParamMap::new().with("thickness", ParamValue::Length(0.05)),
            )
            .unwrap();
        let mesh = project.document().get_mesh(lawn).unwrap();
        let (lo, hi) = mesh.aabb().unwrap();
        assert!((hi[1] - lo[1] - 0.05).abs() < 1e-3);
        assert!(hi[1].abs() < 1e-2 || (hi[1] - 0.05).abs() < 1e-2);
    }

    /// The park sample's ravine (`apps/web/src/ui/parkSample.ts`): rim and
    /// relief heights, 0.5 m light and 2 m heavy contours.
    fn park_ravine(project: &mut Project) -> ElementId {
        const RIM: [[f64; 3]; 7] = [
            [-26.0, -18.0, 0.35],
            [26.0, -18.0, 0.42],
            [28.0, 6.0, 4.6],
            [16.0, 24.0, 5.6],
            [-4.0, 26.0, 5.8],
            [-26.0, 18.0, 5.1],
            [-28.0, 2.0, 4.2],
        ];
        let relief = vec![
            [-8.0, -15.2, 0.22],
            [6.0, -15.2, 0.22],
            [6.0, -8.6, 0.22],
            [-8.0, -8.6, 0.22],
            [-1.0, -14.0, 0.22],
            [-1.0, -11.5, 0.22],
            [-1.0, -9.2, 0.22],
            [2.0, -12.0, 0.22],
            [-4.0, -12.0, 0.22],
            [0.0, -4.0, 0.16],
            [-2.2, 4.0, 0.08],
            [2.4, 10.0, 0.3],
            [0.4, 16.0, 0.95],
            [-16.0, 1.0, 3.4],
            [-14.0, 13.0, 4.1],
            [15.0, 2.0, 2.8],
            [13.0, 14.0, 3.7],
            [8.0, 7.0, 1.45],
            [-18.0, -6.0, 2.15],
            [18.0, -7.0, 1.7],
            [-6.0, 21.0, 4.5],
            [6.0, 21.0, 4.3],
        ];
        let rim: Vec<(f32, f32)> = RIM.iter().map(|p| (p[0] as f32, p[1] as f32)).collect();
        let id = project
            .create_element(
                "apex.terrain",
                poly(&rim),
                ParamMap::new()
                    .with("bottom_offset", ParamValue::Length(0.12))
                    .with("contour_interval", ParamValue::Length(0.5))
                    .with("major_contour_interval", ParamValue::Length(2.0))
                    .with("smooth", ParamValue::Bool(true)),
            )
            .unwrap();
        project
            .set_slab_shape(
                id,
                &crate::SlabShape {
                    z: RIM.iter().map(|p| p[2]).collect(),
                    points: relief,
                    creases: vec![],
                },
            )
            .unwrap();
        id
    }

    /// Constant-width ribbon around a centreline, as the park sample builds
    /// its paths.
    fn ribbon(center: &[(f64, f64)], half: f64) -> Vec<(f64, f64)> {
        let mut left = Vec::new();
        let mut right = Vec::new();
        for i in 0..center.len() {
            let prev = center[i.saturating_sub(1)];
            let next = center[(i + 1).min(center.len() - 1)];
            let (dx, dz) = (next.0 - prev.0, next.1 - prev.1);
            let len = (dx * dx + dz * dz).sqrt().max(1e-9);
            let (dx, dz) = (dx / len, dz / len);
            let (x, z) = center[i];
            left.push((x - dz * half, z + dx * half));
            right.push((x + dz * half, z - dx * half));
        }
        right.reverse();
        left.extend(right);
        left
    }

    fn inside_ring(ring: &[(f64, f64)], x: f64, z: f64) -> bool {
        let mut hit = false;
        let mut j = ring.len() - 1;
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[j]);
            if (a.1 > z) != (b.1 > z) && x < (b.0 - a.0) * (z - a.1) / (b.1 - a.1) + a.0 {
                hit = !hit;
            }
            j = i;
        }
        hit
    }

    fn ring_distance(ring: &[(f64, f64)], x: f64, z: f64) -> f64 {
        (0..ring.len())
            .map(|i| seg_distance(ring[i], ring[(i + 1) % ring.len()], x, z))
            .fold(f64::INFINITY, f64::min)
    }

    fn seg_distance(a: (f64, f64), b: (f64, f64), x: f64, z: f64) -> f64 {
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let l2 = dx * dx + dz * dz;
        let t = if l2 < 1e-18 {
            0.0
        } else {
            (((x - a.0) * dx + (z - a.1) * dz) / l2).clamp(0.0, 1.0)
        };
        let (px, pz) = (a.0 + t * dx, a.1 + t * dz);
        ((x - px).powi(2) + (z - pz).powi(2)).sqrt()
    }

    /// Plan start, plan end, height.
    type LevelSeg = ((f64, f64), (f64, f64), f64);

    /// Level line segments of a line buffer.
    fn level_segs(buf: &[f32]) -> Vec<LevelSeg> {
        buf.chunks(6)
            .filter(|e| e.len() == 6 && (e[1] - e[4]).abs() < 1e-4)
            .filter(|e| (e[0] - e[3]).abs() > 1e-4 || (e[2] - e[5]).abs() > 1e-4)
            .map(|e| {
                (
                    (f64::from(e[0]), f64::from(e[2])),
                    (f64::from(e[3]), f64::from(e[5])),
                    f64::from(e[1]),
                )
            })
            .collect()
    }

    #[test]
    fn the_park_path_carries_every_terrain_isoline_that_crosses_it() {
        let mut project = Project::new();
        let terrain = park_ravine(&mut project);
        const PROMENADE: [(f64, f64); 7] = [
            (0.0, -12.0),
            (-1.6, -6.0),
            (2.4, -0.5),
            (-2.6, 5.0),
            (2.5, 10.5),
            (-1.1, 15.0),
            (0.6, 19.2),
        ];
        let ring = ribbon(&PROMENADE, 1.35);
        let plan: Vec<(f32, f32)> = ring.iter().map(|p| (p.0 as f32, p.1 as f32)).collect();
        let thickness = 0.04;
        let path = project
            .create_element(
                "apex.site_surface",
                poly(&plan),
                ParamMap::new()
                    .with("thickness", ParamValue::Length(thickness))
                    .with("surface_kind", ParamValue::Text("path".into()))
                    .with("placement_mode", ParamValue::Text("draped".into())),
            )
            .unwrap();
        let lift = DRAPE_CLEARANCE + PATH_ON_LAWN + thickness;
        let doc = project.document();
        let ground = doc.get_mesh(terrain).unwrap();
        let crust = doc.get_mesh(path).unwrap();

        // Every point of a terrain isoline inside the path (clear of the
        // outline) has the same isoline on the crust, one lift higher.
        for (heavy, ground_buf, crust_buf) in [
            (false, &ground.minor_edges, &crust.minor_edges),
            (true, &ground.edges, &crust.edges),
        ] {
            let on_crust = level_segs(crust_buf);
            let mut checked = 0;
            for (a, b, y) in level_segs(ground_buf) {
                for k in 0..=4 {
                    let t = f64::from(k) / 4.0;
                    let (x, z) = (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1));
                    if !inside_ring(&ring, x, z) || ring_distance(&ring, x, z) < 0.05 {
                        continue;
                    }
                    checked += 1;
                    let near = on_crust
                        .iter()
                        .filter(|(_, _, cy)| (cy - (y + lift)).abs() < 2e-3)
                        .map(|(ca, cb, _)| seg_distance(*ca, *cb, x, z))
                        .fold(f64::INFINITY, f64::min);
                    assert!(
                        near < 0.03,
                        "{} isoline {y:.2} at ({x:.2}, {z:.2}) stops at the path ({near:.3} m away)",
                        if heavy { "heavy" } else { "light" },
                    );
                }
            }
            assert!(
                checked > 0,
                "the ravine should cross the path with {} isolines",
                if heavy { "heavy" } else { "light" }
            );
        }

        // The valley floor under the V stays below the first 0.5 m step.
        // No terrain isoline crosses it, so the crust stays blank there.
        let level = doc.active_level_id().unwrap();
        let floor: Vec<(f64, f64)> = (0..=20)
            .map(|k| {
                let t = f64::from(k) / 20.0;
                // (-1.6, -6) → (2.4, -0.5) → (-2.6, 5): the V's two arms.
                if t < 0.5 {
                    let u = t * 2.0;
                    (-1.6 + 4.0 * u, -6.0 + 5.5 * u)
                } else {
                    let u = (t - 0.5) * 2.0;
                    (2.4 - 5.0 * u, -0.5 + 5.5 * u)
                }
            })
            .collect();
        for &(x, z) in &floor {
            let h = project.topo_height_at(level, x, z, None).unwrap();
            assert!(h < 0.45, "V floor at ({x}, {z}) is {h}, above a contour");
        }
        let crust_lines: Vec<_> = level_segs(&crust.minor_edges)
            .into_iter()
            .chain(level_segs(&crust.edges))
            .filter(|(_, _, y)| {
                let step = (y - lift) / 0.5;
                (step - step.round()).abs() < 1e-3
            })
            .collect();
        for &(x, z) in &floor {
            for (a, b, y) in &crust_lines {
                let d = seg_distance(*a, *b, x, z);
                assert!(
                    d > 0.6,
                    "invented isoline {y:.2} on the V floor at ({x:.2}, {z:.2})"
                );
            }
        }
    }
}
