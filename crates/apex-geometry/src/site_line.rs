//! A line in plan with one of two bodies.
//!
//! `repeated_line` places vertical posts and straight panels between them.
//! `profile_line` sweeps a vertical rectangle (width across the line, height
//! up) so each span is a straight sloped or level prism. Neither function
//! samples terrain: the caller passes the seated centreline and, for posts,
//! the ground height under each post.
//!
//! A corner — a turn in the polyline, the station where a closed path returns
//! to its first point, or an end whose neighbour is described by [`JoinEnd`] —
//! cuts the section on the angle bisector. The cut is the meeting angle, so a
//! right angle is 45° and any other angle follows the two runs. Free ends stay
//! square. A repeated corner does not grow a second square post: that cap is
//! the butt stub. A posts-only run (`panel_height` at zero) keeps the post.

use crate::mesh::TriangleMesh;

/// Posts and the panels that fill the bays between them.
#[derive(Debug, Clone, Copy)]
pub struct RepeatedLine {
    /// Height of the post above the seated line.
    pub post_height: f64,
    /// Square post size in plan.
    pub post_size: f64,
    /// Plan distance between posts. Below 5 cm, posts sit only on vertices.
    pub spacing: f64,
    /// Vertical panel size above the seated line.
    pub panel_height: f64,
    /// Panel thickness across the line.
    pub panel_thickness: f64,
    /// Extra depth below the lower of the line and the ground.
    pub embed: f64,
    /// Each post stands on the terrain under it. Each panel follows the
    /// straight line between those two ground points, so a bay can slope
    /// while the path chord stays straight.
    pub on_terrain: bool,
    /// Added to the sampled ground when `on_terrain` is set.
    pub lift: f64,
    /// Neighbour meeting the first point, if this end is not free.
    pub join_start: Option<JoinEnd>,
    /// Neighbour meeting the last point, if this end is not free.
    pub join_end: Option<JoinEnd>,
}

/// A neighbour run that shares an endpoint, in plan.
#[derive(Debug, Clone, Copy)]
pub struct JoinEnd {
    /// Unit XZ direction from the shared point, away along the neighbour.
    pub away: [f64; 2],
    /// Neighbour half-width (panel thickness / 2, or profile width / 2).
    pub half_width: f64,
}

/// Rectangular section, width across the line and height straight up.
#[derive(Debug, Clone, Copy)]
pub struct LineProfile {
    pub width: f64,
    pub height: f64,
}

/// Plan gap left between stones so a joint reads as two pieces.
pub const JOINT_GAP: f64 = 0.02;

/// Posts at every vertex and at `spacing` along each span, panels between them.
///
/// `ground(x, z)` is the terrain under a post. `None` leaves the post sitting
/// on the seated line (still embedded by `embed`). A corner (polyline turn,
/// the close of a loop, or [`RepeatedLine::join_start`] / [`RepeatedLine::join_end`])
/// mitres the panels and does not place a post, so the joint is the cut rather
/// than a square cap. With no panel, the corner keeps its post.
pub fn repeated_line(
    points: &[[f64; 3]],
    ground: &impl Fn(f64, f64) -> Option<f64>,
    spec: &RepeatedLine,
) -> TriangleMesh {
    let points = clean(points);
    let mut mesh = TriangleMesh::empty();
    if points.len() < 2 {
        return mesh;
    }
    let post_h = spec.post_height.max(0.0);
    let post_s = spec.post_size.max(0.02);
    let panel_h = spec.panel_height.max(0.0);
    let panel_t = spec.panel_thickness.max(0.005);
    let half = panel_t * 0.5;
    let embed = spec.embed.max(0.0);
    let mitre = panel_h > 1e-4;
    let mut stops: Vec<Stop> = Vec::new();
    for (si, seg) in points.windows(2).enumerate() {
        let tangent = segment_tangent(seg[0], seg[1]);
        let mut pts = stations(seg[0], seg[1], spec.spacing);
        if spec.on_terrain {
            for p in &mut pts {
                if let Some(g) = ground(p[0], p[2]) {
                    p[1] = g + spec.lift;
                }
            }
        }
        for (j, p) in pts.into_iter().enumerate() {
            if j == 0 && si > 0 {
                if mitre {
                    if let Some(prev) = stops.last_mut() {
                        let into_prev = scale2(prev.tangent, -1.0);
                        if let Some(kind) = corner_kind(p, into_prev, half, tangent, half) {
                            prev.kind = kind;
                            prev.p = p;
                        }
                    }
                }
                continue;
            }
            if stops.last().is_some_and(|q| plan_len(q.p, p) < 1e-3) {
                continue;
            }
            stops.push(Stop {
                p,
                tangent,
                kind: StopKind::Post,
            });
        }
    }
    let closed = stops.len() >= 3 && plan_len(stops[0].p, stops[stops.len() - 1].p) < 1e-3;
    if closed {
        stops.pop();
        if mitre && stops.len() >= 2 {
            let into = segment_tangent(stops[0].p, stops[1].p);
            let away = segment_tangent(stops[0].p, stops[stops.len() - 1].p);
            if let Some(kind) = corner_kind(stops[0].p, into, half, away, half) {
                stops[0].kind = kind;
            }
        }
    } else {
        if mitre {
            if let Some(join) = spec.join_start {
                if stops.len() >= 2 {
                    let into = segment_tangent(stops[0].p, stops[1].p);
                    if let Some(kind) =
                        corner_kind(stops[0].p, into, half, join.away, join.half_width)
                    {
                        stops[0].kind = kind;
                    }
                }
            }
            if let Some(join) = spec.join_end {
                if stops.len() >= 2 {
                    let n = stops.len();
                    let into = segment_tangent(stops[n - 1].p, stops[n - 2].p);
                    if let Some(kind) =
                        corner_kind(stops[n - 1].p, into, half, join.away, join.half_width)
                    {
                        stops[n - 1].kind = kind;
                    }
                }
            }
        }
    }
    for stop in &stops {
        if matches!(stop.kind, StopKind::Post) {
            add_post(
                &mut mesh,
                stop.p,
                stop.tangent,
                ground,
                post_s,
                post_h,
                embed,
            );
        }
    }
    if panel_h > 1e-4 {
        for pair in stops.windows(2) {
            add_rail(&mut mesh, &pair[0], &pair[1], post_s, half, panel_h);
        }
        // The closing stop was dropped, so the last bay has to wrap back to
        // the first stop. Both of those stops are already mitred corners.
        if closed && stops.len() >= 2 {
            add_rail(
                &mut mesh,
                &stops[stops.len() - 1],
                &stops[0],
                post_s,
                half,
                panel_h,
            );
        }
    }
    mesh
}

/// A stone shorter than this, once the joint gap is taken out, is not drawn.
const MIN_STONE: f64 = 0.02;

/// Straight stones along `points`.
///
/// `segment` below 5 cm keeps each span as one piece (no extra joints).
/// Otherwise each span is cut every `segment` metres in plan. A remainder
/// too short to stand on its own is kept on the previous stone, so the run
/// still reaches the vertex or the path end. A whole span that short is
/// omitted and its neighbours are not pulled back for a joint that is not
/// there. Surviving joints, including a polyline vertex, are pulled back by
/// half of `gap`. Endpoints keep the input heights.
pub fn profile_segments(points: &[[f64; 3]], segment: f64, gap: f64) -> Vec<[[f64; 3]; 2]> {
    let points = clean(points);
    if points.len() < 2 {
        return Vec::new();
    }
    let half = (gap * 0.5).max(0.0);
    let fold_under = MIN_STONE + gap.max(0.0);
    let mut spans: Vec<Vec<(f64, f64)>> = Vec::with_capacity(points.len() - 1);
    for seg in points.windows(2) {
        let len = plan_len(seg[0], seg[1]);
        if len < 1e-4 {
            spans.push(Vec::new());
            continue;
        }
        if segment < 0.05 {
            spans.push(vec![(0.0, len)]);
            continue;
        }
        let mut ds = vec![0.0];
        let mut d = segment;
        while d < len - 1e-3 {
            ds.push(d);
            d += segment;
        }
        ds.push(len);
        let mut folded: Vec<(f64, f64)> = Vec::new();
        for w in ds.windows(2) {
            let (a, b) = (w[0], w[1]);
            if b - a < 1e-6 {
                continue;
            }
            if b - a < fold_under {
                if let Some(prev) = folded.last_mut() {
                    prev.1 = b;
                    continue;
                }
            }
            folded.push((a, b));
        }
        if folded.len() >= 2 && folded[0].1 - folded[0].0 < fold_under {
            folded[1].0 = folded[0].0;
            folded.remove(0);
        }
        spans.push(folded);
    }
    let any_real = spans
        .iter()
        .any(|span| span.iter().any(|p| p.1 - p.0 >= fold_under));
    if any_real {
        for span in &mut spans {
            span.retain(|p| p.1 - p.0 >= fold_under);
        }
    }
    // (span, start, end, span length)
    let mut pieces: Vec<(usize, f64, f64, f64)> = Vec::new();
    for (si, span) in spans.iter().enumerate() {
        let len = plan_len(points[si], points[si + 1]);
        for &(a, b) in span {
            pieces.push((si, a, b, len));
        }
    }
    let split = segment >= 0.05;
    let mut out = Vec::with_capacity(pieces.len());
    for i in 0..pieces.len() {
        let (si, a, b, len) = pieces[i];
        if len < 1e-6 {
            continue;
        }
        // Inset only when the stone still has a body afterwards. A piece that
        // the gap would erase stays on its full station instead of vanishing
        // and leaving the neighbour short of the vertex.
        let mut start = a;
        let mut end = b;
        if split && i > 0 && stones_meet(pieces[i - 1], pieces[i]) {
            start += half;
        }
        if split && i + 1 < pieces.len() && stones_meet(pieces[i], pieces[i + 1]) {
            end -= half;
        }
        if end - start < MIN_STONE {
            start = a;
            end = b;
        }
        let seg = [points[si], points[si + 1]];
        out.push([
            lerp(seg[0], seg[1], start / len),
            lerp(seg[0], seg[1], end / len),
        ]);
    }
    out
}

/// Consecutive stones share a joint. A span that was omitted is not a joint,
/// so the neighbours run out to their own vertices.
fn stones_meet(prev: (usize, f64, f64, f64), next: (usize, f64, f64, f64)) -> bool {
    let (span, _, end, span_len) = prev;
    let (next_span, start, _, _) = next;
    if span == next_span {
        return (start - end).abs() < 1e-3;
    }
    next_span == span + 1 && start < 1e-3 && (span_len - end).abs() < 1e-3
}

/// Vertical rectangular prism along the seated centreline, mitred in plan.
///
/// `ends` mitres the free ends against a neighbour. Interior turns are always
/// mitred, including the station where a closed path returns to its first
/// point. A `None` end stays a square cap.
pub fn profile_line(
    points: &[[f64; 3]],
    spec: &LineProfile,
    ends: [Option<JoinEnd>; 2],
) -> TriangleMesh {
    let points = clean(points);
    let mut mesh = TriangleMesh::empty();
    if points.len() < 2 || spec.width < 1e-4 || spec.height < 1e-4 {
        return mesh;
    }
    let half = spec.width * 0.5;
    let sides = rails(&points, half, ends);
    for i in 0..points.len() - 1 {
        let [l0, r0] = sides[i].section;
        let [l1, r1] = sides[i + 1].section;
        prism(
            &mut mesh,
            l0,
            r0,
            r1,
            l1,
            spec.height,
            [!sides[i].open, !sides[i + 1].open],
        );
    }
    mesh
}

fn clean(points: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut out = Vec::with_capacity(points.len());
    for p in points {
        if out.last().is_some_and(|q| plan_len(*p, *q) < 1e-4) {
            continue;
        }
        out.push(*p);
    }
    out
}

fn plan_len(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = b[0] - a[0];
    let dz = b[2] - a[2];
    dx.hypot(dz)
}

fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Plan stations on `a → b`, including both ends. Spacing is measured in plan.
fn stations(a: [f64; 3], b: [f64; 3], spacing: f64) -> Vec<[f64; 3]> {
    let len = plan_len(a, b);
    if len < 1e-4 {
        return Vec::new();
    }
    let mut ds = vec![0.0];
    if spacing >= 0.05 {
        let mut d = spacing;
        while d < len - 1e-3 {
            ds.push(d);
            d += spacing;
        }
    }
    ds.push(len);
    ds.into_iter().map(|d| lerp(a, b, d / len)).collect()
}

/// Post positions along `points`. When `on_terrain` is set, each post's
/// height is the ground under it plus `lift`, not the chord through the
/// path vertices. Shared vertices are kept once.
pub fn posts_along(
    points: &[[f64; 3]],
    spacing: f64,
    on_terrain: bool,
    lift: f64,
    ground: &impl Fn(f64, f64) -> Option<f64>,
) -> Vec<[f64; 3]> {
    let points = clean(points);
    let mut out = Vec::new();
    for seg in points.windows(2) {
        let mut stations = stations(seg[0], seg[1], spacing);
        if on_terrain {
            for p in &mut stations {
                if let Some(g) = ground(p[0], p[2]) {
                    p[1] = g + lift;
                }
            }
        }
        for p in stations {
            if out.last().is_some_and(|q| plan_len(*q, p) < 1e-3) {
                continue;
            }
            out.push(p);
        }
    }
    out
}

fn add_post(
    mesh: &mut TriangleMesh,
    at: [f64; 3],
    tangent: [f64; 2],
    ground: &impl Fn(f64, f64) -> Option<f64>,
    size: f64,
    post_height: f64,
    embed: f64,
) {
    let line_y = at[1];
    let bottom = match ground(at[0], at[2]) {
        Some(g) => g.min(line_y) - embed,
        None => line_y - embed,
    };
    let height = line_y + post_height - bottom;
    if height < 1e-4 {
        return;
    }
    add_post_oriented(mesh, at, tangent, size, bottom, height);
}

fn add_post_oriented(
    mesh: &mut TriangleMesh,
    at: [f64; 3],
    tangent: [f64; 2],
    size: f64,
    bottom: f64,
    height: f64,
) {
    let (tx, tz) = (tangent[0], tangent[1]);
    let (nx, nz) = (-tz, tx);
    let h = size * 0.5;
    let corner = |sx: f64, sz: f64| {
        [
            at[0] + (tx * sx + nx * sz) * h,
            bottom,
            at[2] + (tz * sx + nz * sz) * h,
        ]
    };
    prism(
        mesh,
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
        height,
        [true, true],
    );
}

struct Stop {
    p: [f64; 3],
    /// Unit XZ tangent of the span that placed this stop (post orientation).
    tangent: [f64; 2],
    kind: StopKind,
}

enum StopKind {
    Post,
    /// `arms` point away from the point along each run. `halves` match them.
    Corner {
        arms: [[f64; 2]; 2],
        halves: [f64; 2],
    },
}

fn corner_kind(
    at: [f64; 3],
    into_bay: [f64; 2],
    half: f64,
    peer_away: [f64; 2],
    peer_half: f64,
) -> Option<StopKind> {
    let into = unit2(into_bay)?;
    let peer = unit2(peer_away)?;
    raw_miter_points(at, into, half, peer, peer_half)?;
    Some(StopKind::Corner {
        arms: [into, peer],
        halves: [half, peer_half],
    })
}

fn add_rail(mesh: &mut TriangleMesh, a: &Stop, b: &Stop, post_size: f64, half: f64, height: f64) {
    let len = plan_len(a.p, b.p);
    if len < 1e-4 || height < 1e-4 {
        return;
    }
    let travel = segment_tangent(a.p, b.p);
    let inset = (post_size * 0.5 / len).min(0.49);
    let a_post = matches!(a.kind, StopKind::Post);
    let b_post = matches!(b.kind, StopKind::Post);
    if a_post && b_post && inset * 2.0 + 1e-4 >= 1.0 {
        return;
    }
    let t0 = if a_post { inset } else { 0.0 };
    let t1 = if b_post { 1.0 - inset } else { 1.0 };
    if t1 - t0 < 0.02 {
        return;
    }
    let pa = lerp(a.p, b.p, t0);
    let pb = lerp(a.p, b.p, t1);
    let (sec_a, cap_a) = stop_section(a, pa, travel, half, true);
    let (sec_b, cap_b) = stop_section(b, pb, travel, half, false);
    prism(
        mesh,
        sec_a[1],
        sec_a[0],
        sec_b[0],
        sec_b[1],
        height,
        [cap_a, cap_b],
    );
}

/// `[left, right]` of `travel`, and whether the end keeps a cap.
fn stop_section(
    stop: &Stop,
    at: [f64; 3],
    travel: [f64; 2],
    half: f64,
    at_start: bool,
) -> ([[f64; 3]; 2], bool) {
    let StopKind::Corner { arms, halves } = stop.kind else {
        return (square_section(at, travel, half), true);
    };
    let into = if at_start {
        travel
    } else {
        scale2(travel, -1.0)
    };
    let into_u = unit2(into).unwrap_or(into);
    let (peer_away, peer_half, our_half) = if dot2(into_u, arms[0]) >= dot2(into_u, arms[1]) {
        (arms[1], halves[1], halves[0])
    } else {
        (arms[0], halves[0], halves[1])
    };
    match ordered_miter(stop.p, into_u, our_half, peer_away, peer_half, travel) {
        Some(section) => (section, false),
        None => (square_section(at, travel, half), true),
    }
}

fn square_section(at: [f64; 3], travel: [f64; 2], half: f64) -> [[f64; 3]; 2] {
    let n = [-travel[1], travel[0]];
    let left = [at[0] + n[0] * half, at[1], at[2] + n[1] * half];
    let right = [at[0] - n[0] * half, at[1], at[2] - n[1] * half];
    [left, right]
}

/// Two points of the mitre cut, ordered left then right of `travel`.
///
/// `into_bay` is the unit direction from the corner into this run. The cut is
/// the intersection of the two offset faces, so it bisects the meeting angle
/// when the widths match and still closes the corner when they differ.
fn ordered_miter(
    at: [f64; 3],
    into_bay: [f64; 2],
    half: f64,
    peer_away: [f64; 2],
    peer_half: f64,
    travel: [f64; 2],
) -> Option<[[f64; 3]; 2]> {
    let [p, q] = raw_miter_points(at, into_bay, half, peer_away, peer_half)?;
    Some(order_left(at, travel, p, q))
}

fn raw_miter_points(
    at: [f64; 3],
    into_bay: [f64; 2],
    half: f64,
    peer_away: [f64; 2],
    peer_half: f64,
) -> Option<[[f64; 3]; 2]> {
    let a = unit2(into_bay)?;
    let b = unit2(peer_away)?;
    let dot = (a[0] * b[0] + a[1] * b[1]).clamp(-1.0, 1.0);
    let theta = dot.acos();
    if theta < 0.15 || (std::f64::consts::PI - theta) < 0.15 {
        return None;
    }
    let na = [-a[1], a[0]];
    let nb = [-b[1], b[0]];
    let sa = if na[0] * b[0] + na[1] * b[1] >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let sb = if nb[0] * a[0] + nb[1] * a[1] >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let off = |n: [f64; 2], s: f64| [at[0] + n[0] * s, at[2] + n[1] * s];
    let inner = line_hit(off(na, sa * half), a, off(nb, sb * peer_half), b)?;
    let outer = line_hit(off(na, -sa * half), a, off(nb, -sb * peer_half), b)?;
    let cap = 20.0 * half.max(peer_half).max(1e-4);
    let far = |p: [f64; 2]| (p[0] - at[0]).hypot(p[1] - at[2]) > cap;
    if far(inner) || far(outer) {
        return None;
    }
    Some([[inner[0], at[1], inner[1]], [outer[0], at[1], outer[1]]])
}

fn order_left(at: [f64; 3], travel: [f64; 2], p: [f64; 3], q: [f64; 3]) -> [[f64; 3]; 2] {
    let n = [-travel[1], travel[0]];
    let score = |v: [f64; 3]| (v[0] - at[0]) * n[0] + (v[2] - at[2]) * n[1];
    if score(p) >= score(q) {
        [p, q]
    } else {
        [q, p]
    }
}

fn line_hit(p: [f64; 2], d: [f64; 2], q: [f64; 2], e: [f64; 2]) -> Option<[f64; 2]> {
    let den = d[0] * e[1] - d[1] * e[0];
    if den.abs() < 1e-12 {
        return None;
    }
    let w = [q[0] - p[0], q[1] - p[1]];
    let t = (w[0] * e[1] - w[1] * e[0]) / den;
    Some([p[0] + d[0] * t, p[1] + d[1] * t])
}

fn unit2(v: [f64; 2]) -> Option<[f64; 2]> {
    let len = v[0].hypot(v[1]);
    if len < 1e-9 {
        None
    } else {
        Some([v[0] / len, v[1] / len])
    }
}

fn scale2(v: [f64; 2], s: f64) -> [f64; 2] {
    [v[0] * s, v[1] * s]
}

fn dot2(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn segment_tangent(a: [f64; 3], b: [f64; 3]) -> [f64; 2] {
    let len = plan_len(a, b);
    if len < 1e-9 {
        [1.0, 0.0]
    } else {
        [(b[0] - a[0]) / len, (b[2] - a[2]) / len]
    }
}

struct RailPoint {
    section: [[f64; 3]; 2],
    /// Mitre joint: the end cap is omitted so it does not fight the neighbour.
    open: bool,
}

fn rails(points: &[[f64; 3]], half: f64, ends: [Option<JoinEnd>; 2]) -> Vec<RailPoint> {
    let n = points.len();
    let closed = n >= 4 && plan_len(points[0], points[n - 1]) < 1e-4;
    (0..n)
        .map(|i| {
            let c = points[i];
            if closed && (i == 0 || i + 1 == n) {
                let prev = segment_tangent(points[n - 2], points[n - 1]);
                let next = segment_tangent(points[0], points[1]);
                let nrm = miter_left(Some(prev), Some(next));
                let left = [c[0] + nrm[0] * half, c[1], c[2] + nrm[1] * half];
                let right = [c[0] - nrm[0] * half, c[1], c[2] - nrm[1] * half];
                return RailPoint {
                    section: [left, right],
                    open: true,
                };
            }
            if i == 0 {
                if let Some(peer) = ends[0] {
                    let travel = segment_tangent(points[0], points[1]);
                    if let Some(section) =
                        ordered_miter(c, travel, half, peer.away, peer.half_width, travel)
                    {
                        return RailPoint {
                            section,
                            open: true,
                        };
                    }
                }
            }
            if i + 1 == n {
                if let Some(peer) = ends[1] {
                    let travel = segment_tangent(points[n - 2], points[n - 1]);
                    let into = scale2(travel, -1.0);
                    if let Some(section) =
                        ordered_miter(c, into, half, peer.away, peer.half_width, travel)
                    {
                        return RailPoint {
                            section,
                            open: true,
                        };
                    }
                }
            }
            let prev = (i > 0).then(|| segment_tangent(points[i - 1], points[i]));
            let next = (i + 1 < n).then(|| segment_tangent(points[i], points[i + 1]));
            let nrm = miter_left(prev, next);
            let left = [c[0] + nrm[0] * half, c[1], c[2] + nrm[1] * half];
            let right = [c[0] - nrm[0] * half, c[1], c[2] - nrm[1] * half];
            RailPoint {
                section: [left, right],
                open: false,
            }
        })
        .collect()
}

/// Left offset in plan, stretched at a corner so both sides keep `half` width.
fn miter_left(prev: Option<[f64; 2]>, next: Option<[f64; 2]>) -> [f64; 2] {
    let left = |d: [f64; 2]| [-d[1], d[0]];
    match (prev, next) {
        (Some(d0), Some(d1)) => {
            let n0 = left(d0);
            let n1 = left(d1);
            let mx = n0[0] + n1[0];
            let mz = n0[1] + n1[1];
            let len = mx.hypot(mz);
            if len < 1e-8 {
                return n0;
            }
            let m = [mx / len, mz / len];
            let dot = (m[0] * n0[0] + m[1] * n0[1]).max(0.3);
            [m[0] / dot, m[1] / dot]
        }
        (Some(d), None) | (None, Some(d)) => left(d),
        (None, None) => [0.0, 1.0],
    }
}

fn f3(p: [f64; 3]) -> [f32; 3] {
    [p[0] as f32, p[1] as f32, p[2] as f32]
}

fn nrm(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let (ux, uy, uz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let (vx, vy, vz) = (c[0] - a[0], c[1] - a[1], c[2] - a[2]);
    let n = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len < 1e-12 {
        [0.0, 1.0, 0.0]
    } else {
        [n[0] / len, n[1] / len, n[2] / len]
    }
}

fn quad(mesh: &mut TriangleMesh, p: [[f64; 3]; 4]) {
    let q = p.map(f3);
    // The corner order traces the face; the opposite winding points outward.
    let n = nrm(q[0], q[2], q[1]);
    mesh.push_triangle(q[0], q[2], q[1], n);
    mesh.push_triangle(q[0], q[3], q[2], n);
    mesh.push_edge(q[0], q[1]);
    mesh.push_edge(q[1], q[2]);
    mesh.push_edge(q[2], q[3]);
    mesh.push_edge(q[3], q[0]);
}

/// Vertical prism. `bl/br` are the start edge, `fr/fl` the end edge, bottom.
fn prism(
    mesh: &mut TriangleMesh,
    bl: [f64; 3],
    br: [f64; 3],
    fr: [f64; 3],
    fl: [f64; 3],
    height: f64,
    caps: [bool; 2],
) {
    let up = |p: [f64; 3]| [p[0], p[1] + height, p[2]];
    quad(mesh, [bl, fl, fr, br]);
    quad(mesh, [up(bl), up(br), up(fr), up(fl)]);
    if caps[0] {
        quad(mesh, [bl, br, up(br), up(bl)]);
    }
    quad(mesh, [br, fr, up(fr), up(br)]);
    if caps[1] {
        quad(mesh, [fr, fl, up(fl), up(fr)]);
    }
    quad(mesh, [fl, bl, up(bl), up(fl)]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh_volume;

    fn y_span_near(mesh: &TriangleMesh, x: f64, z: f64, r: f64) -> Option<(f32, f32)> {
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        let mut hit = false;
        for p in mesh.positions.chunks(3) {
            let dx = p[0] as f64 - x;
            let dz = p[2] as f64 - z;
            if dx * dx + dz * dz > r * r {
                continue;
            }
            hit = true;
            lo = lo.min(p[1]);
            hi = hi.max(p[1]);
        }
        hit.then_some((lo, hi))
    }

    #[test]
    fn a_straight_profile_is_a_vertical_box() {
        let mesh = profile_line(
            &[[0.0, 0.0, 0.0], [4.0, 1.0, 0.0]],
            &LineProfile {
                width: 0.2,
                height: 0.15,
            },
            [None, None],
        );
        let (lo, hi) = mesh.aabb().expect("aabb");
        assert!((hi[0] - lo[0] - 4.0).abs() < 1e-3, "length");
        assert!(
            (hi[2] - lo[2] - 0.2).abs() < 1e-3,
            "width {}",
            hi[2] - lo[2]
        );
        assert!((hi[1] - 1.15).abs() < 1e-3, "high end top {}", hi[1]);
        assert!(lo[1].abs() < 1e-3, "low end base {}", lo[1]);
        let vol = mesh_volume(&mesh);
        assert!(
            (vol - 4.0 * 0.2 * 0.15).abs() < 1e-3,
            "volume {vol} (outward winding is positive)"
        );
    }

    #[test]
    fn posts_land_on_vertices_and_on_the_spacing() {
        let mesh = repeated_line(
            &[[0.0, 1.0, 0.0], [6.0, 1.0, 0.0]],
            &|_, _| Some(0.0),
            &RepeatedLine {
                post_height: 1.5,
                post_size: 0.1,
                spacing: 2.0,
                panel_height: 1.2,
                panel_thickness: 0.04,
                embed: 0.02,
                on_terrain: false,
                lift: 0.0,
                join_start: None,
                join_end: None,
            },
        );
        for x in [0.0, 2.0, 4.0, 6.0] {
            let (lo, hi) = y_span_near(&mesh, x, 0.0, 0.08).expect("post");
            assert!(lo < -0.01, "post at {x} reaches the ground, bottom {lo}");
            assert!((hi - 2.5).abs() < 1e-2, "post top {hi}");
        }
        // A panel is one prism, so its vertices sit at the bay ends, inset
        // from the posts — not at the middle of the face.
        let (lo, hi) = y_span_near(&mesh, 0.05, 0.0, 0.04).expect("panel");
        assert!(lo > 0.9, "panel stays on the line, bottom {lo}");
        assert!((hi - 2.2).abs() < 1e-2, "panel top {hi}");
    }

    #[test]
    fn a_post_in_a_valley_reaches_the_ground_and_the_panel_does_not() {
        let mesh = repeated_line(
            &[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]],
            &|x, _| {
                if (x - 2.0).abs() < 0.2 {
                    Some(-1.5)
                } else {
                    Some(0.0)
                }
            },
            &RepeatedLine {
                post_height: 1.0,
                post_size: 0.12,
                spacing: 2.0,
                panel_height: 0.8,
                panel_thickness: 0.04,
                embed: 0.02,
                on_terrain: false,
                lift: 0.0,
                join_start: None,
                join_end: None,
            },
        );
        let (lo, hi) = y_span_near(&mesh, 2.0, 0.0, 0.1).expect("mid post");
        assert!(lo < -1.4, "post drops into the valley, bottom {lo}");
        assert!((hi - 1.0).abs() < 1e-2, "post top stays on the line, {hi}");
        let (plo, _) = y_span_near(&mesh, 0.08, 0.0, 0.05).expect("panel");
        assert!(
            plo > -0.05,
            "panel does not follow the valley, bottom {plo}"
        );
    }

    #[test]
    fn each_post_stands_on_its_own_ground_and_the_panel_follows() {
        let ground = |x: f64, _: f64| Some(if x < 5.0 { -0.3 * x } else { -0.3 * (10.0 - x) });
        let spec = RepeatedLine {
            post_height: 1.0,
            post_size: 0.12,
            spacing: 5.0,
            panel_height: 0.8,
            panel_thickness: 0.04,
            embed: 0.02,
            on_terrain: true,
            lift: 0.0,
            join_start: None,
            join_end: None,
        };
        let mesh = repeated_line(&[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], &ground, &spec);
        let (lo, hi) = y_span_near(&mesh, 5.0, 0.0, 0.1).expect("mid post");
        assert!(lo < -1.4, "post stands in the valley, bottom {lo}");
        assert!(
            (hi - (-1.5 + 1.0)).abs() < 0.05,
            "post top follows the ground, not the chord, {hi}"
        );
        // Panel vertices sit at the bay ends, inset from the posts. The end
        // next to the valley is almost at ground -1.5, not on the chord.
        let (plo, phi) = y_span_near(&mesh, 4.94, 0.0, 0.03).expect("panel");
        assert!(plo < -1.3, "panel bottom follows the posts, {plo}");
        assert!(phi < -0.5, "panel top follows the posts, {phi}");
        let posts = posts_along(
            &[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]],
            5.0,
            true,
            0.0,
            &ground,
        );
        assert_eq!(posts.len(), 3);
        assert!((posts[1][1] - (-1.5)).abs() < 1e-6, "cached post height");
    }

    #[test]
    fn a_long_run_splits_into_stones_with_a_gap_at_each_joint() {
        let pieces = profile_segments(&[[0.0, 0.0, 0.0], [3.5, 0.0, 0.0]], 1.0, JOINT_GAP);
        assert_eq!(pieces.len(), 4, "1 + 1 + 1 + 0.5");
        assert!(pieces[0][0][0].abs() < 1e-6, "the outer start is not inset");
        assert!(
            (pieces[3][1][0] - 3.5).abs() < 1e-6,
            "the outer end is not inset"
        );
        let gap = pieces[1][0][0] - pieces[0][1][0];
        assert!((gap - JOINT_GAP).abs() < 1e-6, "joint gap {gap}");
        assert!(
            pieces[3][1][0] - pieces[3][0][0] < 0.5,
            "the last stone is the remainder"
        );
    }

    #[test]
    fn a_two_stone_run_keeps_a_short_stub_on_the_last_stone() {
        let pieces = profile_segments(&[[0.0, 0.0, 0.0], [2.03, 0.0, 0.0]], 1.0, JOINT_GAP);
        assert_eq!(pieces.len(), 2);
        assert!(
            (pieces[1][1][0] - 2.03).abs() < 1e-6,
            "the 3 cm stub is not dropped after the joint inset, got {}",
            pieces[1][1][0]
        );
    }

    #[test]
    fn a_short_remainder_stays_on_the_stone_and_reaches_the_end() {
        let pieces = profile_segments(&[[0.0, 0.0, 0.0], [1.03, 0.0, 0.0]], 1.0, JOINT_GAP);
        assert_eq!(pieces.len(), 1, "the 3 cm stub is not its own stone");
        assert!(pieces[0][0][0].abs() < 1e-6);
        assert!(
            (pieces[0][1][0] - 1.03).abs() < 1e-6,
            "the run reaches the path end, got {}",
            pieces[0][1][0]
        );
    }

    #[test]
    fn a_dropped_span_does_not_pull_the_neighbours_back() {
        let pieces = profile_segments(
            &[
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.03, 0.0, 0.0],
                [2.03, 0.0, 0.0],
            ],
            1.0,
            JOINT_GAP,
        );
        assert_eq!(pieces.len(), 2);
        assert!((pieces[0][1][0] - 1.0).abs() < 1e-6, "reaches the vertex");
        assert!(
            (pieces[1][0][0] - 1.03).abs() < 1e-6,
            "starts at the next vertex"
        );
    }

    fn fence_spec(join_start: Option<JoinEnd>, join_end: Option<JoinEnd>) -> RepeatedLine {
        RepeatedLine {
            post_height: 1.6,
            post_size: 0.12,
            spacing: 2.0,
            panel_height: 1.4,
            panel_thickness: 0.04,
            embed: 0.02,
            on_terrain: false,
            lift: 0.0,
            join_start,
            join_end,
        }
    }

    fn plan_hit(mesh: &TriangleMesh, x: f64, z: f64, r: f64) -> bool {
        mesh.positions.chunks(3).any(|p| {
            let dx = f64::from(p[0]) - x;
            let dz = f64::from(p[2]) - z;
            dx * dx + dz * dz <= r * r
        })
    }

    /// True when a triangle covers the plan point. Panel vertices sit at the
    /// bay ends, so a missing bay is invisible to a vertex probe in the middle.
    fn plan_covers(mesh: &TriangleMesh, x: f64, z: f64) -> bool {
        mesh.indices.chunks(3).any(|tri| {
            let at = |i: u32| {
                let o = i as usize * 3;
                (
                    f64::from(mesh.positions[o]),
                    f64::from(mesh.positions[o + 2]),
                )
            };
            let (ax, az) = at(tri[0]);
            let (bx, bz) = at(tri[1]);
            let (cx, cz) = at(tri[2]);
            let sign = |px: f64, pz: f64, qx: f64, qz: f64, rx: f64, rz: f64| {
                (px - rx) * (qz - rz) - (qx - rx) * (pz - rz)
            };
            let d1 = sign(x, z, ax, az, bx, bz);
            let d2 = sign(x, z, bx, bz, cx, cz);
            let d3 = sign(x, z, cx, cz, ax, az);
            let neg = d1 < -1e-9 || d2 < -1e-9 || d3 < -1e-9;
            let pos = d1 > 1e-9 || d2 > 1e-9 || d3 > 1e-9;
            !(neg && pos)
        })
    }

    #[test]
    fn a_right_angle_panel_corner_is_mitred_without_a_post_stub() {
        let half = 0.02;
        let join = JoinEnd {
            away: [0.0, 1.0],
            half_width: half,
        };
        let mesh = repeated_line(
            &[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]],
            &|_, _| None,
            &fence_spec(Some(join), None),
        );
        // Outer and inner points of a 45° cut, half-width off both axes.
        assert!(
            plan_hit(&mesh, -half, -half, 1e-3),
            "outer mitre point missing"
        );
        assert!(
            plan_hit(&mesh, half, half, 1e-3),
            "inner mitre point missing"
        );
        assert!(
            !plan_hit(&mesh, -0.06, -0.06, 0.02),
            "square post cap still sticks past the cut"
        );
        assert!(
            !plan_hit(&mesh, 0.0, -half, 1e-3),
            "square panel end still sits on the centreline"
        );
    }

    #[test]
    fn a_polyline_corner_mitres_both_bays_onto_the_same_cut() {
        let mesh = repeated_line(
            &[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 0.0, 3.0]],
            &|_, _| None,
            &fence_spec(None, None),
        );
        let half = 0.02;
        // Corner at (4, 0). Runs leave along -X and +Z.
        assert!(plan_hit(&mesh, 4.0 + half, -half, 1.5e-3));
        assert!(plan_hit(&mesh, 4.0 - half, half, 1.5e-3));
        assert!(!plan_hit(&mesh, 4.0 + 0.06, -0.06, 0.02));
    }

    #[test]
    fn a_closed_fence_mitres_the_corner_where_the_path_returns() {
        let mut spec = fence_spec(None, None);
        // Posts only on the vertices, so the closing bay is one panel and a
        // missing wrap leaves its middle empty.
        spec.spacing = 0.0;
        let mesh = repeated_line(
            &[
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [4.0, 0.0, 3.0],
                [0.0, 0.0, 3.0],
                [0.0, 0.0, 0.0],
            ],
            &|_, _| None,
            &spec,
        );
        let half = 0.02;
        assert!(
            plan_hit(&mesh, -half, -half, 1e-3),
            "closing corner outer mitre missing"
        );
        assert!(
            plan_hit(&mesh, half, half, 1e-3),
            "closing corner inner mitre missing"
        );
        assert!(
            !plan_hit(&mesh, -0.06, -0.06, 0.02),
            "closing corner still grows a square post"
        );
        assert!(plan_covers(&mesh, 0.0, 1.5), "closing bay panel is missing");
        assert!(
            plan_covers(&mesh, 0.0, 0.2),
            "closing bay does not reach the mitred start"
        );
        assert!(
            plan_covers(&mesh, 0.0, 2.8),
            "closing bay does not reach the mitred far corner"
        );
        assert!(
            !plan_hit(&mesh, half, 3.0, 1e-3),
            "far end of the closing bay still ends square"
        );
    }

    #[test]
    fn a_posts_only_closed_fence_keeps_the_closing_bay_posts() {
        let mut spec = fence_spec(None, None);
        spec.panel_height = 0.0;
        let mesh = repeated_line(
            &[
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [4.0, 0.0, 3.0],
                [0.0, 0.0, 3.0],
                [0.0, 0.0, 0.0],
            ],
            &|_, _| None,
            &spec,
        );
        assert!(
            plan_hit(&mesh, -0.06, -0.06, 0.02),
            "posts-only closed corner lost its post"
        );
        // Closing span runs toward -Z, so this post corner sits toward the start.
        assert!(
            plan_hit(&mesh, -0.06, 0.94, 0.02),
            "posts-only closing bay lost its post"
        );
    }

    #[test]
    fn a_posts_only_corner_keeps_its_post() {
        let mut spec = fence_spec(None, None);
        spec.panel_height = 0.0;
        let mesh = repeated_line(
            &[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 0.0, 3.0]],
            &|_, _| None,
            &spec,
        );
        // Post vertices sit on the square corners, not at the centre.
        assert!(
            plan_hit(&mesh, 4.06, -0.06, 0.02),
            "posts-only turn lost the corner post"
        );
        let join = JoinEnd {
            away: [0.0, 1.0],
            half_width: 0.02,
        };
        let joined = repeated_line(
            &[[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]],
            &|_, _| None,
            &fence_spec_with_panel(0.0, Some(join), None),
        );
        assert!(
            plan_hit(&joined, -0.06, -0.06, 0.02),
            "posts-only joined end lost the corner post"
        );
    }

    #[test]
    fn a_closed_profile_mitres_the_corner_where_the_path_returns() {
        let half = 0.1;
        let mesh = profile_line(
            &[
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [4.0, 0.0, 3.0],
                [0.0, 0.0, 3.0],
                [0.0, 0.0, 0.0],
            ],
            &LineProfile {
                width: half * 2.0,
                height: 0.15,
            },
            [None, None],
        );
        assert!(
            plan_hit(&mesh, -half, -half, 1e-3),
            "closed profile outer mitre missing"
        );
        assert!(
            plan_hit(&mesh, half, half, 1e-3),
            "closed profile inner mitre missing"
        );
        assert!(
            !plan_hit(&mesh, 0.0, -half, 1e-3),
            "closed profile still ends square on the centreline"
        );
    }

    fn fence_spec_with_panel(
        panel_height: f64,
        join_start: Option<JoinEnd>,
        join_end: Option<JoinEnd>,
    ) -> RepeatedLine {
        let mut spec = fence_spec(join_start, join_end);
        spec.panel_height = panel_height;
        spec
    }

    #[test]
    fn a_zero_segment_length_is_one_piece_per_span() {
        let pieces = profile_segments(
            &[[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 0.0, 2.0]],
            0.0,
            JOINT_GAP,
        );
        assert_eq!(pieces.len(), 2);
        assert!(pieces[0][0][0].abs() < 1e-6);
        assert!((pieces[0][1][0] - 2.0).abs() < 1e-6);
    }
}
