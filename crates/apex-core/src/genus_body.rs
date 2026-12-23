//! Universal genus format: one data shape for every element kind.
//!
//! A [`GenusDef`] (on [`crate::ComponentDefinition::genus`]) describes an
//! element as data:
//!
//! * **params** — the definition's [`crate::ParamSpec`]s; every number in
//!   the body is a formula ([`Expr`]) over them;
//! * **refs** — named reference geometry (points, lines, planes) inside the
//!   genus, also formula-driven;
//! * **body** — an ordered list of items: solids, cuts and nested genus
//!   instances (matryoshka). Each cut carries a target set: the host it is
//!   inserted into, intersecting neighbours (filtered by category) and/or
//!   the genus's own geometry;
//! * **extends** — single inheritance: a child genus overrides param
//!   defaults and replaces / adds / removes body items by id;
//! * **placement** — point, line, or host (with a host category filter).
//!
//! Geometry is built in a yaw-only local frame: `x` along the element
//! (the host wall for hosted elements), `y` up, `z` across (wall normal).

use std::collections::BTreeMap;
use std::fmt;

use apex_geometry::{triangulate_shape, BooleanOp, TriangleMesh};
use glam::Vec3;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::expr::Expr;
use crate::genus::{render_normal_tag, soft_material, GLASS_NORMAL_TAG};
use crate::genus_sketch::{
    plane_coords, plane_point, ref_ids_of, ref_params, sketch_loops, sketch_params, SketchItem,
    REF_PREFIX,
};
use crate::param::{ParamMap, ParamValue};

/// Max nesting depth of genus instances inside genera.
pub const MAX_NESTING: usize = 16;

/// Param injected while building: host thickness at the insertion point.
pub const HOST_DEPTH_PARAM: &str = "host_depth";
/// Param injected while building a line-placed genus: line length.
pub const LENGTH_PARAM: &str = "length";

// ---- Formulas ---------------------------------------------------------

/// A formula: an [`Expr`] that also reads from JSON as a number or a text
/// formula (`"width / 2 - frame_width"`, `min(a, b)`, `max(a, b)`) and is
/// written back as text.
#[derive(Debug, Clone, PartialEq)]
pub struct F(pub Expr);

impl F {
    pub fn c(v: f64) -> Self {
        F(Expr::constant(v))
    }
    pub fn p(id: &str) -> Self {
        F(Expr::param(id))
    }
    pub fn parse(src: &str) -> Result<Self, String> {
        Parser::new(src).parse_all().map(F)
    }
    pub fn eval(&self, params: &ParamMap) -> Result<f64, GenusError> {
        self.0
            .eval(params)
            .map_err(|e| GenusError::Formula(format!("{}: {e}", self)))
    }
    pub fn params(&self, out: &mut Vec<String>) {
        collect_params(&self.0, out);
    }
}

impl Default for F {
    fn default() -> Self {
        F::c(0.0)
    }
}

impl From<Expr> for F {
    fn from(e: Expr) -> Self {
        F(e)
    }
}

impl From<f64> for F {
    fn from(v: f64) -> Self {
        F::c(v)
    }
}

impl From<&str> for F {
    fn from(s: &str) -> Self {
        F::parse(s).unwrap_or_else(|e| panic!("bad built-in formula '{s}': {e}"))
    }
}

fn collect_params(e: &Expr, out: &mut Vec<String>) {
    for id in e.referenced_params() {
        if !out.contains(&id) {
            out.push(id);
        }
    }
}

fn prec(e: &Expr) -> u8 {
    match e {
        Expr::Or { .. } => 1,
        Expr::And { .. } => 2,
        Expr::Cmp { .. } => 3,
        Expr::Add { .. } | Expr::Sub { .. } => 4,
        Expr::Mul { .. } | Expr::Div { .. } => 5,
        Expr::Neg { .. } | Expr::Not { .. } => 6,
        _ => 7,
    }
}

fn write_expr(e: &Expr, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let sub = |x: &Expr, min: u8, f: &mut fmt::Formatter<'_>| -> fmt::Result {
        if prec(x) < min {
            write!(f, "(")?;
            write_expr(x, f)?;
            write!(f, ")")
        } else {
            write_expr(x, f)
        }
    };
    let call = |name: &str, args: &[&Expr], f: &mut fmt::Formatter<'_>| -> fmt::Result {
        write!(f, "{name}(")?;
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write_expr(a, f)?;
        }
        write!(f, ")")
    };
    match e {
        Expr::Const { value } => write!(f, "{value}"),
        Expr::Param { id } => write!(f, "{id}"),
        Expr::Neg { value } => {
            write!(f, "-")?;
            sub(value, 7, f)
        }
        Expr::Not { value } => {
            write!(f, "not ")?;
            sub(value, 6, f)
        }
        Expr::Add { lhs, rhs } => {
            sub(lhs, 4, f)?;
            write!(f, " + ")?;
            sub(rhs, 5, f)
        }
        Expr::Sub { lhs, rhs } => {
            sub(lhs, 4, f)?;
            write!(f, " - ")?;
            sub(rhs, 5, f)
        }
        Expr::Mul { lhs, rhs } => {
            sub(lhs, 5, f)?;
            write!(f, " * ")?;
            sub(rhs, 6, f)
        }
        Expr::Div { lhs, rhs } => {
            sub(lhs, 5, f)?;
            write!(f, " / ")?;
            sub(rhs, 6, f)
        }
        Expr::Cmp { cmp, lhs, rhs } => {
            // Non-associative: both sides bind tighter.
            sub(lhs, 4, f)?;
            write!(f, " {} ", cmp.symbol())?;
            sub(rhs, 4, f)
        }
        Expr::And { lhs, rhs } => {
            sub(lhs, 2, f)?;
            write!(f, " and ")?;
            sub(rhs, 3, f)
        }
        Expr::Or { lhs, rhs } => {
            sub(lhs, 1, f)?;
            write!(f, " or ")?;
            sub(rhs, 2, f)
        }
        Expr::Min { lhs, rhs } => call("min", &[lhs, rhs], f),
        Expr::Max { lhs, rhs } => call("max", &[lhs, rhs], f),
        Expr::If {
            cond,
            then,
            otherwise,
        } => call("if", &[cond, then, otherwise], f),
    }
}

impl fmt::Display for F {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_expr(&self.0, f)
    }
}

impl Serialize for F {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match &self.0 {
            Expr::Const { value } => s.serialize_f64(*value),
            _ => s.serialize_str(&self.to_string()),
        }
    }
}

impl<'de> Deserialize<'de> for F {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Num(f64),
            Text(String),
            Expr(Expr),
        }
        match Raw::deserialize(d)? {
            Raw::Num(v) => Ok(F::c(v)),
            Raw::Text(t) => F::parse(&t).map_err(serde::de::Error::custom),
            Raw::Expr(e) => Ok(F(e)),
        }
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            s: src.as_bytes(),
            i: 0,
        }
    }
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn parse_all(&mut self) -> Result<Expr, String> {
        let e = self.or()?;
        self.ws();
        if self.i != self.s.len() {
            return Err(format!("unexpected input at {}", self.i));
        }
        Ok(e)
    }
    /// Eat `tok` when it is next (after whitespace).
    fn eat_str(&mut self, tok: &str) -> bool {
        self.ws();
        if self.s[self.i..].starts_with(tok.as_bytes()) {
            self.i += tok.len();
            true
        } else {
            false
        }
    }
    /// Eat keyword `kw` when it is next and not the start of a longer name.
    fn eat_kw(&mut self, kw: &str) -> bool {
        self.ws();
        let rest = &self.s[self.i..];
        let boundary = rest
            .get(kw.len())
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || *c == b'_' || *c == b'.'));
        if rest.starts_with(kw.as_bytes()) && boundary {
            self.i += kw.len();
            true
        } else {
            false
        }
    }
    fn or(&mut self) -> Result<Expr, String> {
        let mut e = self.and()?;
        while self.eat_kw("or") || self.eat_str("||") {
            e = e.or(self.and()?);
        }
        Ok(e)
    }
    fn and(&mut self) -> Result<Expr, String> {
        let mut e = self.cmp()?;
        while self.eat_kw("and") || self.eat_str("&&") {
            e = e.and(self.cmp()?);
        }
        Ok(e)
    }
    fn cmp(&mut self) -> Result<Expr, String> {
        use crate::expr::CmpOp;
        let e = self.sum()?;
        let op = [
            ("<=", CmpOp::Le),
            (">=", CmpOp::Ge),
            ("==", CmpOp::Eq),
            ("!=", CmpOp::Ne),
            ("<", CmpOp::Lt),
            (">", CmpOp::Gt),
            ("=", CmpOp::Eq),
        ]
        .into_iter()
        .find(|(t, _)| self.eat_str(t));
        match op {
            Some((_, op)) => Ok(e.cmp(op, self.sum()?)),
            None => Ok(e),
        }
    }
    fn sum(&mut self) -> Result<Expr, String> {
        let mut e = self.product()?;
        loop {
            if self.eat(b'+') {
                e = e + self.product()?;
            } else if self.eat(b'-') {
                e = e - self.product()?;
            } else {
                return Ok(e);
            }
        }
    }
    fn product(&mut self) -> Result<Expr, String> {
        let mut e = self.unary()?;
        loop {
            if self.eat(b'*') {
                e = e * self.unary()?;
            } else if self.eat(b'/') {
                e = e / self.unary()?;
            } else {
                return Ok(e);
            }
        }
    }
    fn unary(&mut self) -> Result<Expr, String> {
        if self.eat(b'-') {
            return Ok(-self.unary()?);
        }
        self.ws();
        if self.s.get(self.i) == Some(&b'!') && self.s.get(self.i + 1) != Some(&b'=') {
            self.i += 1;
            return Ok(self.unary()?.not());
        }
        if self.eat_kw("not") {
            return Ok(self.unary()?.not());
        }
        self.atom()
    }
    fn args(&mut self, name: &str, n: usize) -> Result<Vec<Expr>, String> {
        let mut out = vec![self.or()?];
        while out.len() < n {
            if !self.eat(b',') {
                return Err(format!("{name}() needs {n} arguments"));
            }
            out.push(self.or()?);
        }
        if !self.eat(b')') {
            return Err(format!("{name}() takes {n} arguments; missing ')'"));
        }
        Ok(out)
    }
    fn atom(&mut self) -> Result<Expr, String> {
        self.ws();
        if self.eat(b'(') {
            let e = self.or()?;
            if !self.eat(b')') {
                return Err("missing ')'".into());
            }
            return Ok(e);
        }
        let start = self.i;
        let c = *self.s.get(self.i).ok_or("unexpected end of formula")?;
        if c.is_ascii_digit() || c == b'.' {
            while self.i < self.s.len()
                && (self.s[self.i].is_ascii_digit()
                    || self.s[self.i] == b'.'
                    || self.s[self.i] == b'e')
            {
                self.i += 1;
            }
            let t = std::str::from_utf8(&self.s[start..self.i]).unwrap_or("");
            return t
                .parse::<f64>()
                .map(Expr::constant)
                .map_err(|_| format!("bad number '{t}'"));
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            while self.i < self.s.len()
                && (self.s[self.i].is_ascii_alphanumeric()
                    || self.s[self.i] == b'_'
                    || self.s[self.i] == b'.')
            {
                self.i += 1;
            }
            let name = std::str::from_utf8(&self.s[start..self.i])
                .unwrap_or("")
                .to_string();
            match name.as_str() {
                "true" => return Ok(Expr::constant(1.0)),
                "false" => return Ok(Expr::constant(0.0)),
                "min" | "max" | "if" if self.eat(b'(') => {
                    let n = if name == "if" { 3 } else { 2 };
                    let mut a = self.args(&name, n)?.into_iter();
                    let (x, y) = (a.next().unwrap(), a.next().unwrap());
                    return Ok(match name.as_str() {
                        "min" => x.min(y),
                        "max" => x.max(y),
                        _ => Expr::if_else(x, y, a.next().unwrap()),
                    });
                }
                _ => {}
            }
            return Ok(Expr::param(name));
        }
        Err(format!("unexpected '{}'", c as char))
    }
}

// ---- Data -------------------------------------------------------------

/// How a genus is inserted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GenusPlacement {
    /// One point plus rotation.
    #[default]
    Point,
    /// Along a two-point line (`length` param is injected).
    Line,
    /// Into a host element (like a window into a wall); the host's category
    /// must be in `categories`.
    Host { categories: Vec<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    X,
    Y,
    #[default]
    Z,
}

/// Reference geometry inside a genus (local coordinates, formulas).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefGeom {
    pub id: String,
    #[serde(flatten)]
    pub kind: RefKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ref", rename_all = "snake_case")]
pub enum RefKind {
    Point {
        at: [F; 3],
    },
    Line {
        from: [F; 3],
        to: [F; 3],
    },
    /// A plane through `origin` with normal along a local axis.
    Plane {
        origin: [F; 3],
        #[serde(default)]
        normal: Axis,
    },
    /// An open polyline (sweep paths); anchors at its first point.
    Polyline {
        points: Vec<[F; 3]>,
    },
}

impl RefKind {
    /// Every point of this ref (plane: its origin), as formulas.
    pub fn points(&self) -> Vec<&[F; 3]> {
        match self {
            RefKind::Point { at } => vec![at],
            RefKind::Line { from, to } => vec![from, to],
            RefKind::Plane { origin, .. } => vec![origin],
            RefKind::Polyline { points } => points.iter().collect(),
        }
    }
}

/// Which elements a cut subtracts from. Any combination may be set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CutTargets {
    /// The element this genus is inserted into.
    #[serde(default)]
    pub host: bool,
    /// Other intersecting elements; `Some([])` = any category.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neighbours: Option<Vec<String>>,
    /// This genus's own solids.
    #[serde(default, rename = "self")]
    pub own: bool,
}

impl CutTargets {
    pub fn host() -> Self {
        Self {
            host: true,
            ..Self::default()
        }
    }
    pub fn neighbour_matches(&self, category: &str) -> bool {
        self.neighbours
            .as_ref()
            .is_some_and(|c| c.is_empty() || c.iter().any(|x| x == category))
    }
}

/// Which part of an opening recipe an `opening_part` shape emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OpeningPartKind {
    /// The seamless frame solid.
    Frame,
    /// Sashes, glass, glazing bars, leaves (and the door swing lines).
    Infill,
    #[default]
    All,
}

/// A solid shape in the genus's local frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum Shape {
    /// Axis-aligned box `min..max`.
    Box { min: [F; 3], max: [F; 3] },
    /// Polygon (outer loop, then holes) in a plane, extruded `depth[0]..depth[1]`
    /// along the plane normal. Plane axes: normal z → outline (x, y);
    /// normal x → outline (z, y); normal y → outline (x, z).
    Prism {
        #[serde(default)]
        normal: Axis,
        /// Reference plane/point the outline is relative to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        loops: Vec<Vec<[F; 2]>>,
        /// Drawn outline (replaces `loops`), in the same plane axes.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sketch: Option<Vec<SketchItem>>,
        depth: [F; 2],
        /// Shade curved faces as one surface. Sharp corners (about 28° or
        /// more) stay crisp, and only those creases are drawn as edges.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        smooth: bool,
    },
    /// Closed profile `(r, y)` revolved around the local y axis; or, with
    /// `axis` (a line ref), a `sketch` in the `normal` plane revolved
    /// `angle` degrees (default 360) about that line.
    Revolve {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        profile: Vec<[F; 2]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        #[serde(default = "default_segments")]
        segments: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sketch: Option<Vec<SketchItem>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        normal: Option<Axis>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        axis: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        angle: Option<F>,
        /// Same as prism `smooth`. A round silhouette still needs enough
        /// `segments`; smoothing only removes the faceted shading.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        smooth: bool,
    },
    /// Closed profile loops (outline, then holes) swept along a path: a
    /// `line` / `polyline` ref (`along`) or an inline `path` of local
    /// points. Profile axes: x across the path (horizontal), y up; the
    /// profile is placed as drawn (its origin on the path).
    Sweep {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        profile: Vec<Vec<[F; 2]>>,
        /// Drawn profile in the `normal` plane (replaces `profile`): placed
        /// relative to the path start, seen along the path.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sketch: Option<Vec<SketchItem>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        normal: Option<Axis>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        along: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        path: Vec<[F; 3]>,
        /// Fillet radius at each path corner. Empty or 0 keeps a sharp miter.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bend: Option<F>,
        /// Same as prism `smooth`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        smooth: bool,
    },
    /// Parts of the opening recipe in scope (the nearest genus with an
    /// `opening` recipe), or of its plugin generator.
    OpeningPart {
        #[serde(default)]
        part: OpeningPartKind,
    },
}

fn default_segments() -> u32 {
    24
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BodyItem {
    pub id: String,
    #[serde(flatten)]
    pub kind: BodyKind,
    /// Show condition: the item is built only while this formula is truthy
    /// (non-zero), e.g. `"vent"` (a bool param) or `"width > 1"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<F>,
    /// How the item reads in plan views.
    #[serde(default, skip_serializing_if = "PlanRep::is_auto")]
    pub plan: PlanRep,
}

impl BodyItem {
    pub fn new(id: impl Into<String>, kind: BodyKind) -> Self {
        Self {
            id: id.into(),
            kind,
            visible: None,
            plan: PlanRep::Auto,
        }
    }
}

/// Plan representation of a body item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "show", rename_all = "snake_case")]
pub enum PlanRep {
    /// Cut / projected like any solid (the default).
    #[default]
    Auto,
    /// Not drawn in plan (still built in 3D).
    Hidden,
    /// Not drawn as geometry; these symbol lines are drawn instead, as
    /// `[x0, z0, x1, z1]` in the genus's local plan (x along, z across).
    Symbol { lines: Vec<[F; 4]> },
}

impl PlanRep {
    pub fn is_auto(&self) -> bool {
        matches!(self, PlanRep::Auto)
    }
}

/// A dimension between two refs, shown by editors and returned by
/// `preview_genus`. Optional `param` names the param it displays / drives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenusDim {
    pub id: String,
    pub from: String,
    pub to: String,
    /// Measure along this local axis; default: the `from` plane's normal,
    /// else the straight distance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<Axis>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    /// Locked: editors must not change this distance by dragging (its
    /// param is held while other dims / refs flex the genus).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "item", rename_all = "snake_case")]
pub enum BodyKind {
    Solid {
        #[serde(flatten)]
        shape: Shape,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        glass: bool,
        /// Material name, or the id of a text param holding it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        material: Option<String>,
    },
    Cut {
        #[serde(flatten)]
        shape: Shape,
        #[serde(default)]
        targets: CutTargets,
    },
    /// An instance of another genus, placed relative to a ref of this one.
    Nested {
        genus: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        species: Option<String>,
        /// Ref point/plane origin (or line start) this child sits on.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<String>,
        #[serde(default)]
        offset: [F; 3],
        /// Yaw about local y, degrees.
        #[serde(default)]
        rotation: F,
        /// Child param → formula over this genus's params. Unbound child
        /// params take this genus's same-named value, else their default.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        params: BTreeMap<String, F>,
        /// Mirror the child across its own local YZ plane (left ↔ right),
        /// e.g. the second leaf of a double door.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        mirror: bool,
    },
}

type RefOrigin<'a> = dyn Fn(&Option<String>) -> Result<[f64; 3], GenusError> + 'a;

/// The universal genus body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct GenusDef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<GenusPlacement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<RefGeom>,
    #[serde(default)]
    pub body: Vec<BodyItem>,
    /// Dimensions between refs (editor / preview annotation).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dims: Vec<GenusDim>,
    /// Inherited body item / ref / dim ids to drop.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remove: Vec<String>,
}

/// Id of the nested frame genus used by built-in windows and doors.
pub const OPENING_FRAME_GENUS: &str = "apex.opening.frame";
/// Id of the nested sash / glass / leaf genus.
pub const OPENING_INFILL_GENUS: &str = "apex.opening.infill";

impl GenusDef {
    /// Body every opening genus (window, door, user openings) shares:
    /// nested frame + infill genera and a host cut through the wall.
    pub fn opening_body(host_categories: Vec<String>) -> Self {
        Self {
            extends: None,
            placement: Some(GenusPlacement::Host {
                categories: host_categories,
            }),
            refs: vec![RefGeom {
                id: "sill".into(),
                kind: RefKind::Plane {
                    origin: [F::c(0.0), F::p("sill"), F::c(0.0)],
                    normal: Axis::Y,
                },
            }],
            body: vec![
                BodyItem::new(
                    "frame",
                    BodyKind::Nested {
                        genus: OPENING_FRAME_GENUS.into(),
                        species: None,
                        at: None,
                        offset: Default::default(),
                        rotation: F::c(0.0),
                        params: BTreeMap::new(),
                        mirror: false,
                    },
                ),
                BodyItem::new(
                    "infill",
                    BodyKind::Nested {
                        genus: OPENING_INFILL_GENUS.into(),
                        species: None,
                        at: None,
                        offset: Default::default(),
                        rotation: F::c(0.0),
                        params: BTreeMap::new(),
                        mirror: false,
                    },
                ),
                BodyItem::new(
                    "opening",
                    BodyKind::Cut {
                        shape: Shape::Box {
                            min: ["-width / 2".into(), "sill - 0.02".into(), F::c(-0.6)],
                            max: ["width / 2".into(), "sill + height + 0.02".into(), F::c(0.6)],
                        },
                        targets: CutTargets::host(),
                    },
                ),
            ],
            dims: Vec::new(),
            remove: Vec::new(),
        }
    }

    /// One-item body emitting the given opening part (frame / infill genera).
    pub fn opening_part(part: OpeningPartKind) -> Self {
        Self {
            body: vec![BodyItem::new(
                "part",
                BodyKind::Solid {
                    shape: Shape::OpeningPart { part },
                    glass: false,
                    material: None,
                },
            )],
            ..Self::default()
        }
    }

    pub fn item(&self, id: &str) -> Option<&BodyItem> {
        self.body.iter().find(|b| b.id == id)
    }

    /// Genus ids nested directly in the body.
    pub fn nested_ids(&self) -> Vec<&str> {
        self.body
            .iter()
            .filter_map(|b| match &b.kind {
                BodyKind::Nested { genus, .. } => Some(genus.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Merge this (child) over an already-resolved `parent`: refs and body
    /// items replace by id or append, `remove` drops ids.
    pub fn merged_over(&self, parent: &GenusDef) -> GenusDef {
        let mut refs = parent.refs.clone();
        for r in &self.refs {
            match refs.iter_mut().find(|x| x.id == r.id) {
                Some(slot) => *slot = r.clone(),
                None => refs.push(r.clone()),
            }
        }
        let mut body = parent.body.clone();
        for b in &self.body {
            match body.iter_mut().find(|x| x.id == b.id) {
                Some(slot) => *slot = b.clone(),
                None => body.push(b.clone()),
            }
        }
        let mut dims = parent.dims.clone();
        for d in &self.dims {
            match dims.iter_mut().find(|x| x.id == d.id) {
                Some(slot) => *slot = d.clone(),
                None => dims.push(d.clone()),
            }
        }
        refs.retain(|r| !self.remove.contains(&r.id));
        body.retain(|b| !self.remove.contains(&b.id));
        dims.retain(|d| !self.remove.contains(&d.id));
        GenusDef {
            extends: self.extends.clone(),
            placement: self.placement.clone().or_else(|| parent.placement.clone()),
            refs,
            body,
            dims,
            remove: Vec::new(),
        }
    }

    /// Every param id a formula in this body / its refs reads.
    pub fn referenced_params(&self) -> Vec<String> {
        let mut out = self.formula_names();
        out.retain(|p| !p.starts_with(REF_PREFIX));
        out
    }

    /// Ref ids read by body formulas through `ref.<id>` names.
    pub fn formula_refs(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for n in self.formula_names() {
            if let Some(id) = ref_ids_of(&n) {
                if !out.iter().any(|x| x == id) {
                    out.push(id.to_string());
                }
            }
        }
        out
    }

    /// Every name a formula in this body / its refs reads.
    fn formula_names(&self) -> Vec<String> {
        let mut out = Vec::new();
        let p3 = |a: &[F; 3], out: &mut Vec<String>| a.iter().for_each(|f| f.params(out));
        for r in &self.refs {
            r.kind.points().into_iter().for_each(|a| p3(a, &mut out));
        }
        let shape = |s: &Shape, out: &mut Vec<String>| match s {
            Shape::Box { min, max } => {
                p3(min, out);
                p3(max, out);
            }
            Shape::Prism {
                loops,
                depth,
                sketch,
                ..
            } => {
                loops.iter().flatten().flatten().for_each(|f| f.params(out));
                depth.iter().for_each(|f| f.params(out));
                sketch_params(sketch.as_deref().unwrap_or_default(), out);
            }
            Shape::Revolve {
                profile,
                sketch,
                angle,
                ..
            } => {
                profile.iter().flatten().for_each(|f| f.params(out));
                sketch_params(sketch.as_deref().unwrap_or_default(), out);
                if let Some(a) = angle {
                    a.params(out);
                }
            }
            Shape::Sweep {
                profile,
                path,
                sketch,
                bend,
                ..
            } => {
                sketch_params(sketch.as_deref().unwrap_or_default(), out);
                profile
                    .iter()
                    .flatten()
                    .flatten()
                    .for_each(|f| f.params(out));
                path.iter().for_each(|a| p3(a, out));
                if let Some(b) = bend {
                    b.params(out);
                }
            }
            Shape::OpeningPart { .. } => {}
        };
        for b in &self.body {
            if let Some(v) = &b.visible {
                v.params(&mut out);
            }
            if let PlanRep::Symbol { lines } = &b.plan {
                lines.iter().flatten().for_each(|f| f.params(&mut out));
            }
            match &b.kind {
                BodyKind::Solid { shape: s, .. } | BodyKind::Cut { shape: s, .. } => {
                    shape(s, &mut out)
                }
                BodyKind::Nested {
                    offset,
                    rotation,
                    params,
                    ..
                } => {
                    p3(offset, &mut out);
                    rotation.params(&mut out);
                    params.values().for_each(|f| f.params(&mut out));
                }
            }
        }
        out.retain(|p| p != HOST_DEPTH_PARAM && p != LENGTH_PARAM);
        out
    }

    /// A dim or sweep naming a ref this genus does not have (message).
    pub fn unknown_ref(&self) -> Option<String> {
        let has = |id: &str| self.refs.iter().any(|r| r.id == id);
        for d in &self.dims {
            for r in [&d.from, &d.to] {
                if !has(r) {
                    return Some(format!("dimension '{}' uses unknown ref '{r}'", d.id));
                }
            }
        }
        for b in &self.body {
            if let BodyKind::Solid {
                shape: Shape::Sweep { along: Some(r), .. },
                ..
            }
            | BodyKind::Cut {
                shape: Shape::Sweep { along: Some(r), .. },
                ..
            } = &b.kind
            {
                let ok = self.refs.iter().any(|x| {
                    x.id == *r && matches!(x.kind, RefKind::Line { .. } | RefKind::Polyline { .. })
                });
                if !ok {
                    return Some(format!(
                        "sweep '{}' needs a line or polyline ref '{r}'",
                        b.id
                    ));
                }
            }
            if let BodyKind::Solid {
                shape: Shape::Revolve { axis: Some(r), .. },
                ..
            }
            | BodyKind::Cut {
                shape: Shape::Revolve { axis: Some(r), .. },
                ..
            } = &b.kind
            {
                if !self
                    .refs
                    .iter()
                    .any(|x| x.id == *r && matches!(x.kind, RefKind::Line { .. }))
                {
                    return Some(format!(
                        "revolve '{}' needs a line ref '{r}' as its axis",
                        b.id
                    ));
                }
            }
        }
        for r in self.formula_refs() {
            if !has(&r) {
                return Some(format!("a formula reads unknown ref '{REF_PREFIX}{r}'"));
            }
        }
        None
    }

    pub fn has_cuts(&self, pred: impl Fn(&CutTargets) -> bool) -> bool {
        self.body
            .iter()
            .any(|b| matches!(&b.kind, BodyKind::Cut { targets, .. } if pred(targets)))
    }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GenusError {
    #[error("genus cycle: {0}")]
    Cycle(String),
    #[error("genus nesting deeper than {MAX_NESTING}: {0}")]
    TooDeep(String),
    #[error("unknown genus '{0}'")]
    Unknown(String),
    #[error("unknown genus ref '{0}'")]
    UnknownRef(String),
    #[error("formula {0}")]
    Formula(String),
    #[error("{0}")]
    Other(String),
}

// ---- Building ---------------------------------------------------------

/// Yaw-only frame: `u` local x, +Y local y, `n` local z.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GenusFrame {
    pub origin: Vec3,
    pub u: Vec3,
    pub n: Vec3,
}

impl GenusFrame {
    pub fn from_yaw(origin: Vec3, yaw: f32) -> Self {
        let u = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        Self {
            origin,
            u,
            n: Vec3::new(-u.z, 0.0, u.x),
        }
    }
    pub fn along(origin: Vec3, u: Vec3) -> Self {
        Self {
            origin,
            u,
            n: Vec3::new(-u.z, 0.0, u.x),
        }
    }
    pub fn point(&self, p: [f64; 3]) -> Vec3 {
        self.origin + self.u * p[0] as f32 + Vec3::Y * p[1] as f32 + self.n * p[2] as f32
    }
    fn dir(&self, axis: Axis) -> Vec3 {
        match axis {
            Axis::X => self.u,
            Axis::Y => Vec3::Y,
            Axis::Z => self.n,
        }
    }
    /// Child frame at local point `p`, rotated `yaw` (radians) about y.
    pub fn child(&self, p: [f64; 3], yaw: f32) -> Self {
        let (s, c) = yaw.sin_cos();
        let u = self.u * c - self.n * s;
        Self::along(self.point(p), u)
    }
}

/// A cut leaving the genus (host / neighbour targets), in world space.
#[derive(Debug, Clone)]
pub struct GenusCut {
    /// Item path, e.g. `opening` or `frame/notch`.
    pub path: String,
    pub targets: CutTargets,
    pub mesh: TriangleMesh,
    /// The cut as stacked vertical prisms (plan footprint in xz, world y
    /// range), so layered hosts can subtract it exactly: one prism for boxes
    /// and plan sketches, horizontal bands for front / side sketches. Empty
    /// when the shape has no such form (revolve, sweep).
    pub prisms: Vec<(Vec<[f64; 2]>, f64, f64)>,
}

/// One built solid (kept separate so self cuts stay robust booleans).
#[derive(Debug, Clone)]
pub struct GenusSolid {
    pub path: String,
    pub mesh: TriangleMesh,
    pub glass: bool,
    /// Resolved material name (`material` on the solid), if any.
    pub material: Option<String>,
    /// Plan representation is not `auto` (hidden, or a symbol instead).
    pub plan_hidden: bool,
}

#[derive(Debug, Clone, Default)]
pub struct GenusBuild {
    pub solids: Vec<GenusSolid>,
    /// Loose lines (door swing).
    pub lines: TriangleMesh,
    pub cuts: Vec<GenusCut>,
    /// Self cuts that failed as booleans (reported, not fatal).
    pub warnings: Vec<String>,
    /// Plan symbol lines (`plan: {show: symbol}`), world space, at the
    /// genus origin height.
    pub plan_lines: Vec<[Vec3; 2]>,
}

impl GenusBuild {
    /// Reflect everything across the plane through `origin` with normal `n`
    /// (unit, horizontal): positions, normals, edges, cut footprints and
    /// plan lines. Triangle winding is reversed so faces stay outward.
    pub fn reflect(&mut self, origin: Vec3, n: Vec3) {
        let point = |p: Vec3| p - n * (2.0 * (p - origin).dot(n));
        for s in &mut self.solids {
            reflect_mesh(&mut s.mesh, origin, n);
        }
        reflect_mesh(&mut self.lines, origin, n);
        for c in &mut self.cuts {
            reflect_mesh(&mut c.mesh, origin, n);
            for (foot, _, _) in &mut c.prisms {
                for q in foot.iter_mut() {
                    let w = point(Vec3::new(q[0] as f32, 0.0, q[1] as f32));
                    *q = [w.x as f64, w.z as f64];
                }
                foot.reverse();
            }
        }
        for l in &mut self.plan_lines {
            *l = [point(l[0]), point(l[1])];
        }
    }

    pub fn mesh(&self) -> TriangleMesh {
        let mut out = TriangleMesh::empty();
        // With an exact kernel active, the opaque solids (frame, sashes,
        // leaves) become one seamless union. Glass and render-tagged parts
        // (wood, foliage, a lamp head, a glow pool) stay separate: the
        // kernel drops non-unit normals, and the tag is the only colour.
        let opaque: Vec<&TriangleMesh> = self
            .solids
            .iter()
            .filter(|s| !s.glass && !s.mesh.is_empty() && !render_tagged(&s.mesh))
            .map(|s| &s.mesh)
            .collect();
        let united = if crate::kroute::active() && !opaque.is_empty() {
            crate::kroute::union_parts(&opaque)
        } else {
            None
        };
        for s in &self.solids {
            if united.is_some() && !s.glass && !render_tagged(&s.mesh) {
                continue;
            }
            out.append(&s.mesh);
        }
        if let Some(u) = &united {
            out.append(u);
        }
        out.append(&self.lines);
        out
    }
}

/// What the builder needs from the registry.
pub trait GenusSource {
    /// Flattened (inheritance-resolved) genus, its param specs' resolver and
    /// the opening recipe it carries.
    fn genus_entry(&self, id: &str) -> Option<GenusEntry<'_>>;
    /// Opening geometry for a recipe (plugin generator or built-in).
    fn opening_parts(
        &self,
        recipe: &crate::genus::OpeningRecipe,
        params: &ParamMap,
        host_depth: f64,
    ) -> Result<crate::genus::OpeningGeometry, String>;
    /// Species values of `species` if it belongs to `genus`.
    fn species_values(&self, genus: &str, species: &str) -> Option<ParamMap>;
}

pub struct GenusEntry<'a> {
    pub def: &'a crate::ComponentDefinition,
    pub genus: &'a GenusDef,
}

/// Inputs to one build.
pub struct BuildInput<'a> {
    pub genus_id: &'a str,
    pub params: &'a ParamMap,
    pub frame: GenusFrame,
    pub host_depth: f64,
    pub length: f64,
}

pub fn build_genus(src: &dyn GenusSource, input: &BuildInput) -> Result<GenusBuild, GenusError> {
    let mut stack = Vec::new();
    build_level(
        src,
        input.genus_id,
        input.params,
        input.frame,
        input.host_depth,
        input.length,
        None,
        "",
        &mut stack,
    )
}

/// Check that nesting from `id` is acyclic and within depth.
pub fn check_nesting(src: &dyn GenusSource, id: &str) -> Result<(), GenusError> {
    fn walk(src: &dyn GenusSource, id: &str, stack: &mut Vec<String>) -> Result<(), GenusError> {
        if stack.iter().any(|s| s == id) {
            stack.push(id.into());
            return Err(GenusError::Cycle(stack.join(" → ")));
        }
        if stack.len() >= MAX_NESTING {
            return Err(GenusError::TooDeep(stack.join(" → ")));
        }
        let entry = src
            .genus_entry(id)
            .ok_or_else(|| GenusError::Unknown(id.into()))?;
        stack.push(id.into());
        for child in entry.genus.nested_ids() {
            walk(src, child, stack)?;
        }
        stack.pop();
        Ok(())
    }
    walk(src, id, &mut Vec::new())
}

fn eval3(a: &[F; 3], p: &ParamMap) -> Result<[f64; 3], GenusError> {
    Ok([a[0].eval(p)?, a[1].eval(p)?, a[2].eval(p)?])
}

/// One evaluated ref, in genus coordinates (`preview_genus`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RefOut {
    pub id: String,
    /// `point` | `line` | `plane` | `polyline`.
    pub kind: &'static str,
    pub points: Vec<[f64; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normal: Option<Axis>,
}

/// One evaluated dimension, in genus coordinates (`preview_genus`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DimOut {
    pub id: String,
    pub from: String,
    pub to: String,
    /// Anchor points on `from` / `to` (ref origins).
    pub a: [f64; 3],
    pub b: [f64; 3],
    /// Measured distance (m).
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

/// Evaluate every ref of `genus` with `params` (injected values included).
pub fn eval_refs(genus: &GenusDef, params: &ParamMap) -> Result<Vec<RefOut>, GenusError> {
    genus
        .refs
        .iter()
        .map(|r| {
            let points = r
                .kind
                .points()
                .into_iter()
                .map(|a| eval3(a, params))
                .collect::<Result<Vec<_>, _>>()?;
            let (kind, normal) = match &r.kind {
                RefKind::Point { .. } => ("point", None),
                RefKind::Line { .. } => ("line", None),
                RefKind::Plane { normal, .. } => ("plane", Some(*normal)),
                RefKind::Polyline { .. } => ("polyline", None),
            };
            Ok(RefOut {
                id: r.id.clone(),
                kind,
                points,
                normal,
            })
        })
        .collect()
}

/// Measure every dim of `genus` against evaluated `refs`.
pub fn eval_dims(genus: &GenusDef, refs: &[RefOut]) -> Result<Vec<DimOut>, GenusError> {
    let find = |id: &str| {
        refs.iter()
            .find(|r| r.id == id)
            .ok_or_else(|| GenusError::UnknownRef(id.into()))
    };
    genus
        .dims
        .iter()
        .map(|d| {
            let (fa, fb) = (find(&d.from)?, find(&d.to)?);
            let a = fa.points.first().copied().unwrap_or([0.0; 3]);
            let b = fb.points.first().copied().unwrap_or([0.0; 3]);
            let delta = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let axis = d.axis.or(fa.normal);
            let value = match axis {
                Some(Axis::X) => delta[0].abs(),
                Some(Axis::Y) => delta[1].abs(),
                Some(Axis::Z) => delta[2].abs(),
                None => (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt(),
            };
            Ok(DimOut {
                id: d.id.clone(),
                from: d.from.clone(),
                to: d.to.clone(),
                a,
                b,
                value,
                param: d.param.clone(),
                locked: d.locked,
            })
        })
        .collect()
}

/// `params` plus the build-injected `host_depth` / `length` when absent.
pub fn with_injected(params: &ParamMap, host_depth: f64, length: f64) -> ParamMap {
    let mut p = params.clone();
    if p.get(HOST_DEPTH_PARAM).is_none() {
        p.set(HOST_DEPTH_PARAM, ParamValue::Length(host_depth));
    }
    if p.get(LENGTH_PARAM).is_none() {
        p.set(LENGTH_PARAM, ParamValue::Length(length));
    }
    p
}

#[allow(clippy::too_many_arguments)]
fn build_level(
    src: &dyn GenusSource,
    id: &str,
    params: &ParamMap,
    frame: GenusFrame,
    host_depth: f64,
    length: f64,
    inherited_opening: Option<(&crate::genus::OpeningRecipe, &ParamMap)>,
    prefix: &str,
    stack: &mut Vec<String>,
) -> Result<GenusBuild, GenusError> {
    if stack.iter().any(|s| s == id) {
        stack.push(id.into());
        return Err(GenusError::Cycle(stack.join(" → ")));
    }
    if stack.len() >= MAX_NESTING {
        return Err(GenusError::TooDeep(stack.join(" → ")));
    }
    let entry = src
        .genus_entry(id)
        .ok_or_else(|| GenusError::Unknown(id.into()))?;
    let p = with_injected(params, host_depth, length);
    // Opening recipe in scope and the params it evaluates with: the owner's
    // params overlaid by this level's (so bound child values win).
    let (opening, opening_params) = match (&entry.def.opening, inherited_opening) {
        (Some(r), _) => (Some(r), p.clone()),
        (None, Some((r, owner))) => (Some(r), owner.merged(&p)),
        (None, None) => (None, p.clone()),
    };
    stack.push(id.into());

    // Reference geometry: origin point (+ normal) per ref id.
    let mut refs: BTreeMap<&str, ([f64; 3], Axis)> = BTreeMap::new();
    for r in &entry.genus.refs {
        let v = match &r.kind {
            RefKind::Point { at } => (eval3(at, &p)?, Axis::Y),
            RefKind::Line { from, .. } => (eval3(from, &p)?, Axis::Y),
            RefKind::Plane { origin, normal } => (eval3(origin, &p)?, *normal),
            RefKind::Polyline { points } => match points.first() {
                Some(a) => (eval3(a, &p)?, Axis::Y),
                None => ([0.0; 3], Axis::Y),
            },
        };
        refs.insert(r.id.as_str(), v);
    }
    // Full point lists of line / polyline refs, evaluated on demand (sweeps).
    let ref_points = |id: &str| -> Result<Vec<[f64; 3]>, GenusError> {
        let r = entry
            .genus
            .refs
            .iter()
            .find(|r| r.id == id)
            .ok_or_else(|| GenusError::UnknownRef(id.into()))?;
        r.kind.points().into_iter().map(|a| eval3(a, &p)).collect()
    };
    let ref_origin = |r: &Option<String>| -> Result<[f64; 3], GenusError> {
        match r {
            None => Ok([0.0; 3]),
            Some(id) => refs
                .get(id.as_str())
                .map(|v| v.0)
                .ok_or_else(|| GenusError::UnknownRef(id.clone())),
        }
    };

    // Shape formulas may read refs (`ref.<id>`, `ref.<id>.x|y|z`).
    let p = ref_params(
        &p,
        entry.genus.refs.iter().filter_map(|r| {
            let (at, normal) = refs.get(r.id.as_str())?;
            let plane = matches!(r.kind, RefKind::Plane { .. }).then_some(*normal);
            Some((r.id.as_str(), *at, plane))
        }),
    );
    let ref_line = |id: &str| -> Result<[[f64; 3]; 2], GenusError> {
        match entry
            .genus
            .refs
            .iter()
            .find(|r| r.id == id)
            .map(|r| &r.kind)
        {
            Some(RefKind::Line { from, to }) => Ok([eval3(from, &p)?, eval3(to, &p)?]),
            _ => Err(GenusError::UnknownRef(id.into())),
        }
    };

    let mut out = GenusBuild::default();
    let mut self_cuts: Vec<(String, TriangleMesh)> = Vec::new();
    for item in &entry.genus.body {
        if let Some(cond) = &item.visible {
            if !crate::expr::truthy(cond.eval(&p)?) {
                continue;
            }
        }
        let path = format!("{prefix}{}", item.id);
        if let PlanRep::Symbol { lines } = &item.plan {
            for l in lines {
                let (x0, z0, x1, z1) = (
                    l[0].eval(&p)?,
                    l[1].eval(&p)?,
                    l[2].eval(&p)?,
                    l[3].eval(&p)?,
                );
                out.plan_lines
                    .push([frame.point([x0, 0.0, z0]), frame.point([x1, 0.0, z1])]);
            }
        }
        let plan_hidden = !item.plan.is_auto();
        let first_solid = out.solids.len();
        match &item.kind {
            BodyKind::Solid {
                shape,
                glass,
                material,
            } => {
                if let Shape::OpeningPart { part } = shape {
                    let Some(recipe) = opening else {
                        continue;
                    };
                    let geo = src
                        .opening_parts(recipe, &opening_params, host_depth)
                        .map_err(GenusError::Other)?;
                    for (k, op) in geo.parts.iter().enumerate() {
                        let keep = match part {
                            OpeningPartKind::All => true,
                            OpeningPartKind::Frame => op.frame,
                            OpeningPartKind::Infill => !op.frame,
                        };
                        if !keep {
                            continue;
                        }
                        let mut mesh = TriangleMesh::empty();
                        let one = crate::genus::OpeningGeometry {
                            parts: vec![op.clone()],
                            lines: vec![],
                        };
                        crate::genus::emit_opening(&mut mesh, &one, frame.origin, frame.u, frame.n);
                        out.solids.push(GenusSolid {
                            path: format!("{path}#{k}"),
                            mesh,
                            glass: op.glass,
                            material: None,
                            plan_hidden,
                        });
                    }
                    if *part != OpeningPartKind::Frame {
                        let lines = crate::genus::OpeningGeometry {
                            parts: vec![],
                            lines: geo.lines.clone(),
                        };
                        crate::genus::emit_opening(
                            &mut out.lines,
                            &lines,
                            frame.origin,
                            frame.u,
                            frame.n,
                        );
                    }
                    continue;
                }
                let (mut mesh, _) =
                    shape_mesh(shape, &p, &frame, &ref_origin, &ref_points, &ref_line)?;
                if *glass {
                    tag(&mut mesh, GLASS_NORMAL_TAG);
                }
                // A text param of that id holds the material; else it is a name.
                let material = material
                    .as_ref()
                    .map(|m| p.text(m).map(str::to_string).unwrap_or_else(|| m.clone()));
                if let Some(scale) = material.as_deref().and_then(render_normal_tag) {
                    tag(&mut mesh, scale);
                }
                if material.as_deref().is_some_and(soft_material) {
                    soften(&mut mesh);
                }
                out.solids.push(GenusSolid {
                    path,
                    mesh,
                    glass: *glass,
                    material,
                    plan_hidden,
                });
            }
            BodyKind::Cut { shape, targets } => {
                let (mesh, prisms) =
                    shape_mesh(shape, &p, &frame, &ref_origin, &ref_points, &ref_line)?;
                if targets.own {
                    self_cuts.push((path.clone(), mesh.clone()));
                }
                if targets.host || targets.neighbours.is_some() {
                    out.cuts.push(GenusCut {
                        path,
                        targets: targets.clone(),
                        mesh,
                        prisms,
                    });
                }
            }
            BodyKind::Nested {
                genus,
                species,
                at,
                offset,
                rotation,
                params: bindings,
                mirror,
            } => {
                let child = src
                    .genus_entry(genus)
                    .ok_or_else(|| GenusError::Unknown(genus.clone()))?;
                let mut raw = ParamMap::new();
                if let Some(v) = species
                    .as_deref()
                    .and_then(|s| src.species_values(genus, s))
                {
                    raw = v;
                }
                for spec in &child.def.params {
                    if bindings.contains_key(&spec.id) {
                        continue;
                    }
                    if let Some(v) = params.get(&spec.id) {
                        if species.is_none() || raw.get(&spec.id).is_none() {
                            raw.set(spec.id.clone(), v.clone());
                        }
                    }
                }
                for (k, f) in bindings {
                    raw.set(k.clone(), ParamValue::Number(f.eval(&p)?));
                }
                let child_params = child
                    .def
                    .resolve_params(&raw)
                    .map_err(|e| GenusError::Other(format!("{path}: {e}")))?;
                let base = ref_origin(at)?;
                let off = eval3(offset, &p)?;
                let at_p = [base[0] + off[0], base[1] + off[1], base[2] + off[2]];
                let yaw = (rotation.eval(&p)? as f32).to_radians();
                let child_frame = frame.child(at_p, yaw);
                let mut sub = build_level(
                    src,
                    genus,
                    &child_params,
                    child_frame,
                    host_depth,
                    length,
                    opening.map(|r| (r, &opening_params)),
                    &format!("{path}/"),
                    stack,
                )?;
                if *mirror {
                    sub.reflect(child_frame.origin, child_frame.u);
                }
                out.solids.extend(sub.solids);
                out.lines.append(&sub.lines);
                out.cuts.extend(sub.cuts);
                out.warnings.extend(sub.warnings);
                out.plan_lines.extend(sub.plan_lines);
            }
        }
        if plan_hidden {
            for solid in &mut out.solids[first_solid..] {
                solid.plan_hidden = true;
            }
        }
    }
    stack.pop();

    // Self cuts: real booleans against each own solid, in body order.
    for (cut_path, cut) in &self_cuts {
        for solid in &mut out.solids {
            match crate::kroute::kbool(&solid.mesh, cut, BooleanOp::Subtract) {
                Ok(mut m) => {
                    if let Some(scale) = solid.material.as_deref().and_then(render_normal_tag) {
                        tag(&mut m, scale);
                    } else if solid.glass {
                        tag(&mut m, GLASS_NORMAL_TAG);
                    }
                    if solid.material.as_deref().is_some_and(soft_material) {
                        soften(&mut m);
                    }
                    solid.mesh = m;
                }
                Err(e) => out
                    .warnings
                    .push(format!("self cut {cut_path} on {}: {e}", solid.path)),
            }
        }
    }
    Ok(out)
}

/// Mirror a mesh across a plane (see [`GenusBuild::reflect`]).
fn reflect_mesh(mesh: &mut TriangleMesh, origin: Vec3, n: Vec3) {
    let flip = |v: &mut [f32], point: bool| {
        for c in v.chunks_mut(3) {
            let p = Vec3::new(c[0], c[1], c[2]);
            let d = if point { (p - origin).dot(n) } else { p.dot(n) };
            c.copy_from_slice(&(p - n * (2.0 * d)).to_array());
        }
    };
    flip(&mut mesh.positions, true);
    flip(&mut mesh.normals, false);
    flip(&mut mesh.edges, true);
    flip(&mut mesh.minor_edges, true);
    for t in mesh.indices.chunks_mut(3) {
        t.swap(1, 2);
    }
}

/// True when a solid carries a non-unit normal tag (glass, ghost, wood,
/// foliage, a lamp head, a glow pool). Those parts must not enter the
/// kernel union: `solidify` drops any normal that is not unit length.
fn render_tagged(mesh: &TriangleMesh) -> bool {
    mesh.normals.chunks(3).any(|n| {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        (len - 1.0).abs() > 0.25
    })
}

/// Creases sharper than this stay sharp on a soft material.
const SOFT_CREASE_DEG: f32 = 70.0;

/// Soft material (see [`soft_material`]): drop CAD edges and average the
/// normals of faces that meet at a shallow crease. The tag (normal length)
/// is kept, so the renderer still picks the same albedo.
fn soften(mesh: &mut TriangleMesh) {
    mesh.edges.clear();
    mesh.minor_edges.clear();
    if mesh.indices.is_empty() {
        return;
    }
    let pos = |i: u32| {
        let k = i as usize * 3;
        Vec3::new(
            mesh.positions[k],
            mesh.positions[k + 1],
            mesh.positions[k + 2],
        )
    };
    // Area-weighted face normals, facing the way the stored normal does.
    let faces: Vec<Vec3> = mesh
        .indices
        .chunks(3)
        .map(|t| {
            let k = t[0] as usize * 3;
            let dir = Vec3::from_slice(&mesh.normals[k..k + 3]).normalize_or_zero();
            let area = (pos(t[1]) - pos(t[0]))
                .cross(pos(t[2]) - pos(t[0]))
                .length();
            dir * area
        })
        .collect();
    // Corners grouped by position (0.1 mm), whatever the indexing.
    let key = |p: Vec3| {
        (
            (p.x * 1e4).round() as i64,
            (p.y * 1e4).round() as i64,
            (p.z * 1e4).round() as i64,
        )
    };
    let mut at: std::collections::HashMap<(i64, i64, i64), Vec<usize>> =
        std::collections::HashMap::new();
    for (f, t) in mesh.indices.chunks(3).enumerate() {
        for &i in t {
            at.entry(key(pos(i))).or_default().push(f);
        }
    }
    let cos_crease = SOFT_CREASE_DEG.to_radians().cos();
    // Corners are per face (revolve and sweep do not share vertices), so
    // each corner takes the smooth normal of its own face's side.
    let mut normals = mesh.normals.clone();
    for (f, t) in mesh.indices.chunks(3).enumerate() {
        let own = faces[f].normalize_or_zero();
        for &i in t {
            let k = i as usize * 3;
            let scale = Vec3::from_slice(&mesh.normals[k..k + 3]).length();
            let sum: Vec3 = at[&key(pos(i))]
                .iter()
                .map(|&g| faces[g])
                .filter(|n| n.normalize_or_zero().dot(own) >= cos_crease)
                .sum();
            normals[k..k + 3].copy_from_slice(&(sum.normalize_or(own) * scale).to_array());
        }
    }
    mesh.normals = normals;
}

fn tag(mesh: &mut TriangleMesh, t: f32) {
    for n in mesh.normals.chunks_mut(3) {
        let v = Vec3::new(n[0], n[1], n[2]).normalize_or_zero() * t;
        n.copy_from_slice(&v.to_array());
    }
}

type Prism = Vec<(Vec<[f64; 2]>, f64, f64)>;

/// One horizontal band: `(v0, v1, [(u0, u1)])`.
type Band = (f64, f64, Vec<(f64, f64)>);

/// Horizontal bands `(v0, v1, [(u0, u1)])` of closed loops in a vertical
/// (u, v = up) plane, even-odd filled. Straight vertical / horizontal edges
/// are exact; slanted ones (arches, gables) step in bands of about 2.5 cm.
fn horizontal_bands(loops: &[Vec<[f64; 2]>]) -> Vec<Band> {
    const STEP: f64 = 0.025;
    const MAX_BANDS: usize = 400;
    let edges: Vec<([f64; 2], [f64; 2])> = loops
        .iter()
        .filter(|l| l.len() >= 3)
        .flat_map(|l| (0..l.len()).map(move |i| (l[i], l[(i + 1) % l.len()])))
        .collect();
    let mut vs: Vec<f64> = edges.iter().map(|e| e.0[1]).collect();
    vs.sort_by(f64::total_cmp);
    vs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let spans_at = |v: f64| {
        let mut xs: Vec<f64> = edges
            .iter()
            .filter(|(p, q)| (p[1] <= v) != (q[1] <= v))
            .map(|(p, q)| p[0] + (v - p[1]) / (q[1] - p[1]) * (q[0] - p[0]))
            .collect();
        xs.sort_by(f64::total_cmp);
        xs.as_chunks::<2>()
            .0
            .iter()
            .map(|&[a, b]| (a, b))
            .filter(|(a, b)| b - a > 1e-9)
            .collect::<Vec<_>>()
    };
    let mut out: Vec<Band> = Vec::new();
    for w in vs.windows(2) {
        let (lo, hi) = (w[0], w[1]);
        let slanted = edges.iter().any(|(p, q)| {
            p[1].min(q[1]) < hi - 1e-9 && p[1].max(q[1]) > lo + 1e-9 && (p[0] - q[0]).abs() > 1e-9
        });
        let n = if slanted {
            ((hi - lo) / STEP).ceil().clamp(1.0, 64.0) as usize
        } else {
            1
        };
        for k in 0..n {
            let (v0, v1) = (
                lo + (hi - lo) * k as f64 / n as f64,
                lo + (hi - lo) * (k + 1) as f64 / n as f64,
            );
            let spans = spans_at((v0 + v1) * 0.5);
            if spans.is_empty() {
                continue;
            }
            match out.last_mut() {
                Some(last) if (last.1 - v0).abs() < 1e-9 && last.2 == spans => last.1 = v1,
                _ => out.push((v0, v1, spans)),
            }
        }
        if out.len() > MAX_BANDS {
            return Vec::new();
        }
    }
    out
}

type RefPoints<'a> = dyn Fn(&str) -> Result<Vec<[f64; 3]>, GenusError> + 'a;
type RefLine<'a> = dyn Fn(&str) -> Result<[[f64; 3]; 2], GenusError> + 'a;

fn eval_loops(loops: &[Vec<[F; 2]>], p: &ParamMap) -> Result<Vec<Vec<[f64; 2]>>, GenusError> {
    loops
        .iter()
        .map(|l| {
            l.iter()
                .map(|q| Ok([q[0].eval(p)?, q[1].eval(p)?]))
                .collect::<Result<Vec<_>, GenusError>>()
        })
        .collect()
}

fn shape_mesh(
    shape: &Shape,
    p: &ParamMap,
    frame: &GenusFrame,
    ref_origin: &RefOrigin,
    ref_points: &RefPoints,
    ref_line: &RefLine,
) -> Result<(TriangleMesh, Prism), GenusError> {
    let mut mesh = TriangleMesh::empty();
    match shape {
        Shape::Box { min, max } => {
            let (a, b) = (eval3(min, p)?, eval3(max, p)?);
            let lo = [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])];
            let hi = [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])];
            let outline = vec![
                [lo[0], lo[2]],
                [hi[0], lo[2]],
                [hi[0], hi[2]],
                [lo[0], hi[2]],
            ];
            let local = GenusFrame {
                origin: frame.origin,
                u: frame.u,
                n: frame.n,
            };
            emit_prism(
                &mut mesh,
                std::slice::from_ref(&outline),
                local.origin,
                local.u,
                local.n,
                Vec3::Y,
                lo[1],
                hi[1],
            );
            let foot = outline
                .iter()
                .map(|q| {
                    let w = frame.point([q[0], 0.0, q[1]]);
                    [w.x as f64, w.z as f64]
                })
                .collect();
            let y = frame.origin.y as f64;
            Ok((mesh, vec![(foot, y + lo[1], y + hi[1])]))
        }
        Shape::Prism {
            normal,
            on,
            loops,
            sketch,
            depth,
            smooth,
        } => {
            let o = ref_origin(on)?;
            let origin = frame.point(o);
            let loops = match sketch {
                Some(items) => sketch_loops(items, p)?,
                None => eval_loops(loops, p)?,
            };
            let (d0, d1) = (depth[0].eval(p)?, depth[1].eval(p)?);
            let (a, b, c) = match normal {
                Axis::Z => (frame.u, Vec3::Y, frame.n),
                Axis::X => (frame.n, Vec3::Y, -frame.u),
                Axis::Y => (frame.u, frame.n, Vec3::Y),
            };
            let _ = frame.dir(*normal);
            emit_prism(&mut mesh, &loops, origin, a, b, c, d0, d1);
            if *smooth {
                smooth_shading(&mut mesh);
            }
            let y = origin.y as f64;
            let plan = |u: f64, d: f64| {
                let w = origin + a * u as f32 + c * d as f32;
                [w.x as f64, w.z as f64]
            };
            let prisms = if loops.is_empty() {
                Vec::new()
            } else if *normal == Axis::Y {
                let foot = loops[0]
                    .iter()
                    .map(|q| {
                        let w = origin + a * q[0] as f32 + b * q[1] as f32;
                        [w.x as f64, w.z as f64]
                    })
                    .collect();
                vec![(foot, y + d0.min(d1), y + d0.max(d1))]
            } else {
                // Sketch plane is vertical (b = up): stack horizontal bands.
                horizontal_bands(&loops)
                    .into_iter()
                    .flat_map(|(v0, v1, spans)| {
                        spans.into_iter().map(move |(u0, u1)| {
                            let foot = vec![plan(u0, d0), plan(u1, d0), plan(u1, d1), plan(u0, d1)];
                            (foot, y + v0, y + v1)
                        })
                    })
                    .collect()
            };
            Ok((mesh, prisms))
        }
        Shape::Revolve {
            profile,
            on,
            segments,
            sketch,
            normal,
            axis,
            angle,
            smooth,
        } => {
            let seg = (*segments).clamp(3, 256);
            let turn = match angle {
                Some(a) => a.eval(p)?.clamp(-360.0, 360.0).to_radians(),
                None => std::f64::consts::TAU,
            };
            if let Some(line) = axis {
                let items = sketch
                    .as_deref()
                    .ok_or_else(|| GenusError::Other("revolve: the axis needs a sketch".into()))?;
                let loops = sketch_loops(items, p)?;
                if loops.len() > 1 {
                    return Err(GenusError::Other(
                        "revolve: the profile must be one loop".into(),
                    ));
                }
                let [a, b] = ref_line(line)?;
                let (prof, o, dir, radial) =
                    revolve_about(&loops[0], normal.unwrap_or_default(), a, b)?;
                let to_world = |v: [f64; 3]| frame.point(v) - frame.point([0.0; 3]);
                emit_revolve(
                    &mut mesh,
                    &prof,
                    frame.point(o),
                    to_world(dir).normalize_or_zero(),
                    to_world(radial).normalize_or_zero(),
                    seg,
                    turn,
                );
                if *smooth {
                    smooth_shading(&mut mesh);
                }
                return Ok((mesh, Vec::new()));
            }
            let o = frame.point(ref_origin(on)?);
            let prof: Vec<[f64; 2]> = match sketch {
                Some(items) => {
                    let loops = sketch_loops(items, p)?;
                    loops[0].iter().map(|q| [q[0].max(0.0), q[1]]).collect()
                }
                None => profile
                    .iter()
                    .map(|q| Ok([q[0].eval(p)?.max(0.0), q[1].eval(p)?]))
                    .collect::<Result<_, GenusError>>()?,
            };
            emit_revolve(&mut mesh, &prof, o, Vec3::Y, frame.u, seg, turn);
            if *smooth {
                smooth_shading(&mut mesh);
            }
            Ok((mesh, Vec::new()))
        }
        Shape::Sweep {
            profile,
            sketch,
            normal,
            along,
            path,
            bend,
            smooth,
        } => {
            let mut pts: Vec<[f64; 3]> = match along {
                Some(r) => ref_points(r)?,
                None => path.iter().map(|a| eval3(a, p)).collect::<Result<_, _>>()?,
            };
            if let Some(radius) = bend {
                let radius = radius.eval(p)?;
                if radius > 1e-6 {
                    pts = fillet_polyline(&pts, radius);
                }
            }
            let loops: Vec<Vec<[f64; 2]>> = match sketch {
                Some(items) => {
                    let loops = sketch_loops(items, p)?;
                    profile_at_path_start(&loops, normal.unwrap_or_default(), &pts)?
                }
                None => eval_loops(profile, p)?,
            };
            let loops: Vec<Vec<[f32; 2]>> = loops
                .iter()
                .map(|l| l.iter().map(|q| [q[0] as f32, q[1] as f32]).collect())
                .collect();
            let mut mesh = sweep_mesh(&loops, &pts, frame)?;
            if *smooth {
                smooth_shading(&mut mesh);
            }
            Ok((mesh, Vec::new()))
        }
        Shape::OpeningPart { .. } => Ok((mesh, Vec::new())),
    }
}

/// Replace sharp corners of a polyline with arcs of radius `radius`.
/// The radius shrinks so neighbouring fillets do not meet. A turn under
/// about 2° is left sharp. A closed path that repeats its first point
/// fillets that seam as well; an open path keeps its two ends sharp.
pub fn fillet_polyline(pts: &[[f64; 3]], radius: f64) -> Vec<[f64; 3]> {
    let n = pts.len();
    if n < 3 || radius <= 1e-6 {
        return pts.to_vec();
    }
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let add = |a: [f64; 3], b: [f64; 3]| [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
    let scale = |a: [f64; 3], s: f64| [a[0] * s, a[1] * s, a[2] * s];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let len = |a: [f64; 3]| dot(a, a).sqrt();
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let norm = |a: [f64; 3]| {
        let l = len(a);
        if l < 1e-12 {
            a
        } else {
            scale(a, 1.0 / l)
        }
    };
    // A closed path repeats its first point. Every corner, including the
    // seam, is filleted; an open path keeps its two ends sharp.
    let closed = n >= 4 && len(sub(pts[0], pts[n - 1])) < 1e-8;
    let count = if closed { n - 1 } else { n };
    let mut out = Vec::new();
    if !closed {
        out.push(pts[0]);
    }
    let first = if closed { 0 } else { 1 };
    let last = if closed { count } else { n - 1 };
    for i in first..last {
        let b = pts[i];
        let prev = if closed {
            pts[(i + count - 1) % count]
        } else {
            pts[i - 1]
        };
        let next = if closed {
            pts[(i + 1) % count]
        } else {
            pts[i + 1]
        };
        let va = sub(prev, b);
        let vc = sub(next, b);
        let (la, lc) = (len(va), len(vc));
        if la < 1e-8 || lc < 1e-8 {
            out.push(b);
            continue;
        }
        let ua = scale(va, 1.0 / la);
        let uc = scale(vc, 1.0 / lc);
        let incoming = scale(ua, -1.0);
        let delta = dot(incoming, uc).clamp(-1.0, 1.0).acos();
        if delta < 2.0_f64.to_radians() || delta > std::f64::consts::PI - 1e-3 {
            out.push(b);
            continue;
        }
        let tan_half = (delta * 0.5).tan();
        if tan_half < 1e-8 {
            out.push(b);
            continue;
        }
        let t = (radius * tan_half).min(la * 0.45).min(lc * 0.45);
        let r = t / tan_half;
        let t1 = add(b, scale(ua, t));
        let t2 = add(b, scale(uc, t));
        let bis = norm(add(ua, uc));
        let half = dot(ua, uc).clamp(-1.0, 1.0).acos() * 0.5;
        let dist = if half.sin().abs() < 1e-6 {
            r
        } else {
            r / half.sin()
        };
        let center = add(b, scale(bis, dist));
        let v1 = sub(t1, center);
        let v2 = sub(t2, center);
        let axis = cross(v1, v2);
        if len(axis) < 1e-10 || len(v1) < 1e-10 {
            out.push(b);
            continue;
        }
        let axis_n = norm(axis);
        let ang = dot(norm(v1), norm(v2)).clamp(-1.0, 1.0).acos();
        let steps = ((ang / 12.0_f64.to_radians()).ceil() as usize).max(2);
        out.push(t1);
        for s in 1..steps {
            let a = ang * s as f64 / steps as f64;
            let (sn, cs) = (a.sin(), a.cos());
            // Rodrigues: v cos + (axis × v) sin + axis (axis · v) (1 − cos).
            let rotated = add(
                add(scale(v1, cs), scale(cross(axis_n, v1), sn)),
                scale(axis_n, dot(axis_n, v1) * (1.0 - cs)),
            );
            out.push(add(center, rotated));
        }
        out.push(t2);
    }
    if closed {
        if let Some(start) = out.first().copied() {
            out.push(start);
        }
    } else {
        out.push(pts[n - 1]);
    }
    out
}

/// Average normals across faces that meet more gently than about 28°, and
/// keep an edge only on a crease or a boundary. Faces join transitively, so
/// a curved fan stays one smooth group even when it wraps past 28° from any
/// one face. Flat faces and sharp rims stay sharp.
fn smooth_shading(mesh: &mut TriangleMesh) {
    let nvert = mesh.vertex_count();
    let ntri = mesh.triangle_count();
    if ntri == 0 || mesh.indices.len() != ntri * 3 || mesh.positions.len() < nvert * 3 {
        return;
    }
    let crease = 28.0_f32.to_radians().cos();
    let pos = |i: u32| {
        let i = i as usize * 3;
        Vec3::new(
            mesh.positions[i],
            mesh.positions[i + 1],
            mesh.positions[i + 2],
        )
    };
    let mut face_n = vec![Vec3::ZERO; ntri];
    for (t, n) in face_n.iter_mut().enumerate() {
        let a = pos(mesh.indices[t * 3]);
        let b = pos(mesh.indices[t * 3 + 1]);
        let c = pos(mesh.indices[t * 3 + 2]);
        *n = (b - a).cross(c - a).normalize_or_zero();
    }
    // Vertices from `push_triangle` are not shared. Weld by position so
    // faces that meet can share a normal. 0.01 mm.
    let key = |p: Vec3| {
        (
            (p.x * 1.0e5).round() as i64,
            (p.y * 1.0e5).round() as i64,
            (p.z * 1.0e5).round() as i64,
        )
    };
    let mut weld_of = vec![0u32; nvert];
    let mut keys: BTreeMap<(i64, i64, i64), u32> = BTreeMap::new();
    let mut weld_pos: Vec<[f32; 3]> = Vec::new();
    for (i, slot) in weld_of.iter_mut().enumerate() {
        let p = pos(i as u32);
        let k = key(p);
        *slot = if let Some(&id) = keys.get(&k) {
            id
        } else {
            let id = weld_pos.len() as u32;
            keys.insert(k, id);
            weld_pos.push(p.to_array());
            id
        };
    }
    let mut groups: Vec<Vec<u32>> = vec![Vec::new(); weld_pos.len()];
    for (i, &w) in weld_of.iter().enumerate() {
        groups[w as usize].push(i as u32);
    }
    let mut out_n = vec![[0.0_f32; 3]; nvert];
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for group in &groups {
        let mut parent: Vec<usize> = (0..group.len()).collect();
        for i in 0..group.len() {
            let ni = face_n[group[i] as usize / 3];
            if ni.length_squared() == 0.0 {
                continue;
            }
            for j in (i + 1)..group.len() {
                let nj = face_n[group[j] as usize / 3];
                if ni.dot(nj) >= crease {
                    let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                    if a != b {
                        parent[b] = a;
                    }
                }
            }
        }
        let mut acc = vec![Vec3::ZERO; group.len()];
        for i in 0..group.len() {
            acc[find(&mut parent, i)] += face_n[group[i] as usize / 3];
        }
        for i in 0..group.len() {
            let root = find(&mut parent, i);
            let avg = acc[root].normalize_or_zero();
            let own = face_n[group[i] as usize / 3];
            out_n[group[i] as usize] = if avg.length_squared() > 0.0 {
                avg.to_array()
            } else {
                own.to_array()
            };
        }
    }
    mesh.normals.clear();
    for n in &out_n {
        mesh.normals.extend_from_slice(n);
    }
    mesh.edges.clear();
    let mut edges: BTreeMap<(u32, u32), Vec<Vec3>> = BTreeMap::new();
    for (t, n) in face_n.iter().enumerate() {
        if n.length_squared() == 0.0 {
            continue;
        }
        let tri = [
            mesh.indices[t * 3],
            mesh.indices[t * 3 + 1],
            mesh.indices[t * 3 + 2],
        ];
        for e in 0..3 {
            let a = weld_of[tri[e] as usize];
            let b = weld_of[tri[(e + 1) % 3] as usize];
            if a == b {
                continue;
            }
            let key = if a < b { (a, b) } else { (b, a) };
            edges.entry(key).or_default().push(*n);
        }
    }
    for ((a, b), ns) in edges {
        let feature = ns.len() < 2 || ns.iter().any(|n| ns[0].dot(*n) < crease);
        if feature {
            let pa = weld_pos[a as usize];
            let pb = weld_pos[b as usize];
            let d = Vec3::from_array(pa) - Vec3::from_array(pb);
            if d.length_squared() > 1e-12 {
                mesh.push_edge(pa, pb);
            }
        }
    }
}

/// Sweep closed `loops` (outline first) along local `pts`, profile as drawn.
fn sweep_mesh(
    loops: &[Vec<[f32; 2]>],
    pts: &[[f64; 3]],
    frame: &GenusFrame,
) -> Result<TriangleMesh, GenusError> {
    use apex_geometry::{Curve, Justification, Profile, SweepOptions};
    let err = |e: apex_geometry::GeometryError| GenusError::Other(format!("sweep: {e}"));
    let world: Vec<Vec3> = pts.iter().map(|q| frame.point(*q)).collect();
    if world.len() < 2 {
        return Err(GenusError::Other(
            "sweep: path needs at least two points".into(),
        ));
    }
    let (outer, holes) = loops
        .split_first()
        .ok_or_else(|| GenusError::Other("sweep: empty profile".into()))?;
    let profile = Profile::new(outer.clone(), holes.to_vec()).map_err(err)?;
    let curve = if world.len() == 2 {
        Curve::line(world[0], world[1])
    } else {
        Curve::Polyline { points: world }
    };
    let opts = SweepOptions::with_justification(Justification::Origin);
    apex_geometry::sweep(&profile, &curve, &opts).map_err(err)
}

fn signed_area(ring: &[[f64; 2]]) -> f64 {
    let mut a = 0.0;
    for i in 0..ring.len() {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        a += p[0] * q[1] - q[0] * p[1];
    }
    a * 0.5
}

fn tri(mesh: &mut TriangleMesh, a: Vec3, b: Vec3, d: Vec3, nn: Vec3) {
    if (b - a).cross(d - a).dot(nn) >= 0.0 {
        mesh.push_triangle(a.to_array(), b.to_array(), d.to_array(), nn.to_array());
    } else {
        mesh.push_triangle(a.to_array(), d.to_array(), b.to_array(), nn.to_array());
    }
}

/// Closed prism: `loops` in the `(a, b)` plane at `origin`, extruded
/// `d0..d1` along `c`. Edges on cap outlines and real corners only.
#[allow(clippy::too_many_arguments)]
pub fn emit_prism(
    mesh: &mut TriangleMesh,
    loops: &[Vec<[f64; 2]>],
    origin: Vec3,
    a: Vec3,
    b: Vec3,
    c: Vec3,
    d0: f64,
    d1: f64,
) {
    let (d0, d1) = (d0.min(d1) as f32, d0.max(d1) as f32);
    if d1 - d0 < 1e-6 {
        return;
    }
    // Right-handed (a, b, c)? Otherwise mirror b so outward normals hold.
    let flip = a.cross(b).dot(c) < 0.0;
    let b = if flip { -b } else { b };
    let loops: Vec<Vec<[f64; 2]>> = loops
        .iter()
        .enumerate()
        .filter(|(_, l)| l.len() >= 3)
        .map(|(i, l)| {
            let mut l: Vec<[f64; 2]> = l.clone();
            if flip {
                l.iter_mut().for_each(|q| q[1] = -q[1]);
            }
            if (i == 0) != (signed_area(&l) > 0.0) {
                l.reverse();
            }
            l
        })
        .collect();
    if loops.is_empty() {
        return;
    }
    let pt = |q: [f64; 2], d: f32| origin + a * q[0] as f32 + b * q[1] as f32 + c * d;
    for t in triangulate_shape(&loops) {
        for (d, nn) in [(d0, -c), (d1, c)] {
            tri(mesh, pt(t[0], d), pt(t[1], d), pt(t[2], d), nn);
        }
    }
    for lp in &loops {
        let m = lp.len();
        for k in 0..m {
            let (q0, q1) = (lp[k], lp[(k + 1) % m]);
            let (dx, dy) = ((q1[0] - q0[0]) as f32, (q1[1] - q0[1]) as f32);
            if dx.abs() + dy.abs() < 1e-9 {
                continue;
            }
            let nn = (a * dy - b * dx).normalize_or_zero();
            let (pa, pb, qa, qb) = (pt(q0, d0), pt(q0, d1), pt(q1, d0), pt(q1, d1));
            tri(mesh, pa, qa, qb, nn);
            tri(mesh, pa, qb, pb, nn);
            mesh.push_edge(pa.to_array(), qa.to_array());
            mesh.push_edge(pb.to_array(), qb.to_array());
            let o = lp[(k + m - 1) % m];
            let (v0, v1) = ([q0[0] - o[0], q0[1] - o[1]], [q1[0] - q0[0], q1[1] - q0[1]]);
            let l0 = (v0[0] * v0[0] + v0[1] * v0[1]).sqrt();
            let l1 = (v1[0] * v1[0] + v1[1] * v1[1]).sqrt();
            if l0 > 1e-9 && l1 > 1e-9 {
                let cos = (v0[0] * v1[0] + v0[1] * v1[1]) / (l0 * l1);
                if cos < 20f64.to_radians().cos() {
                    mesh.push_edge(pa.to_array(), pb.to_array());
                }
            }
        }
    }
}

/// Profile `(r, h)` of a sketch loop about the line `a → b` (local), with
/// the axis origin, direction and the radial start direction (local).
#[allow(clippy::type_complexity)]
fn revolve_about(
    ring: &[[f64; 2]],
    normal: Axis,
    a: [f64; 3],
    b: [f64; 3],
) -> Result<(Vec<[f64; 2]>, [f64; 3], [f64; 3], [f64; 3]), GenusError> {
    let (qa, depth) = plane_coords(normal, a);
    let (qb, _) = plane_coords(normal, b);
    let d = [qb[0] - qa[0], qb[1] - qa[1]];
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
    if len < 1e-9 {
        return Err(GenusError::Other(
            "revolve: the axis must lie in the sketch plane".into(),
        ));
    }
    let t = [d[0] / len, d[1] / len];
    // Signed distance from the axis (left of a → b is positive).
    let rh: Vec<[f64; 2]> = ring
        .iter()
        .map(|q| {
            let v = [q[0] - qa[0], q[1] - qa[1]];
            [t[0] * v[1] - t[1] * v[0], t[0] * v[0] + t[1] * v[1]]
        })
        .collect();
    let left = rh.iter().any(|q| q[0] > 1e-9);
    let right = rh.iter().any(|q| q[0] < -1e-9);
    if left && right {
        return Err(GenusError::Other(
            "revolve: the profile crosses the axis".into(),
        ));
    }
    let side = if right { -1.0 } else { 1.0 };
    let prof = rh.iter().map(|q| [q[0] * side, q[1]]).collect();
    let o = plane_point(normal, qa, depth);
    let tip = plane_point(normal, [qa[0] + t[0], qa[1] + t[1]], depth);
    let off = plane_point(normal, [qa[0] - t[1] * side, qa[1] + t[0] * side], depth);
    let dir = [tip[0] - o[0], tip[1] - o[1], tip[2] - o[2]];
    let radial = [off[0] - o[0], off[1] - o[1], off[2] - o[2]];
    Ok((prof, o, dir, radial))
}

/// Sweep profile loops from sketch-plane coordinates: relative to the path
/// start, in the sweep's start frame (x = up × tangent, y = tangent × x).
fn profile_at_path_start(
    loops: &[Vec<[f64; 2]>],
    normal: Axis,
    pts: &[[f64; 3]],
) -> Result<Vec<Vec<[f64; 2]>>, GenusError> {
    let (s, n) = match pts {
        [s, n, ..] => (
            Vec3::from_array(s.map(|v| v as f32)),
            Vec3::from_array(n.map(|v| v as f32)),
        ),
        _ => {
            return Err(GenusError::Other(
                "sweep: path needs at least two points".into(),
            ))
        }
    };
    let t = (n - s).normalize_or_zero();
    let x = Vec3::Y
        .cross(t)
        .try_normalize()
        .or_else(|| Vec3::Z.cross(t).try_normalize())
        .unwrap_or(Vec3::X);
    let y = t.cross(x);
    let (_, depth) = plane_coords(normal, pts[0]);
    Ok(loops
        .iter()
        .map(|l| {
            l.iter()
                .map(|q| {
                    let w = Vec3::from_array(plane_point(normal, *q, depth).map(|v| v as f32)) - s;
                    [w.dot(x) as f64, w.dot(y) as f64]
                })
                .collect()
        })
        .collect())
}

/// Solid of revolution of a closed `(r, h)` profile about `axis` through
/// `origin` (radial start `u`), turned `turn` radians; capped when partial.
fn emit_revolve(
    mesh: &mut TriangleMesh,
    profile: &[[f64; 2]],
    origin: Vec3,
    axis: Vec3,
    u: Vec3,
    seg: u32,
    turn: f64,
) {
    if profile.len() < 3 || turn.abs() < 1e-6 {
        return;
    }
    let (u, turn) = if turn < 0.0 {
        // Turning backwards = turning forwards from the end.
        let t = turn as f32;
        (u * t.cos() + axis.cross(u) * t.sin(), -turn)
    } else {
        (u, turn)
    };
    let n = axis.cross(u);
    let mut prof = profile.to_vec();
    if signed_area(&prof) < 0.0 {
        prof.reverse();
    }
    let full = turn >= std::f64::consts::TAU - 1e-9;
    let seg = if full {
        seg
    } else {
        ((seg as f64 * turn / std::f64::consts::TAU).ceil() as u32).max(1)
    };
    let step = turn as f32 / seg as f32;
    let radial = |j: f32| {
        let t = j * step;
        u * t.cos() + n * t.sin()
    };
    let at = |q: [f64; 2], j: u32| origin + radial(j as f32) * q[0] as f32 + axis * q[1] as f32;
    if !full {
        // End caps: the profile at the start and at the end of the turn.
        let tris = triangulate_shape(std::slice::from_ref(&prof));
        for (j, nn) in [(0, -n), (seg, -radial(seg as f32).cross(axis))] {
            for t in &tris {
                tri(mesh, at(t[0], j), at(t[1], j), at(t[2], j), nn);
            }
            let m = prof.len();
            for k in 0..m {
                mesh.push_edge(
                    at(prof[k], j).to_array(),
                    at(prof[(k + 1) % m], j).to_array(),
                );
            }
        }
    }
    let m = prof.len();
    for j in 0..seg {
        let mid = radial(j as f32 + 0.5);
        for k in 0..m {
            let (q0, q1) = (prof[k], prof[(k + 1) % m]);
            let (dr, dy) = ((q1[0] - q0[0]) as f32, (q1[1] - q0[1]) as f32);
            let nn = (mid * dy - axis * dr).normalize_or_zero();
            let (a, b, c, d) = (at(q0, j), at(q1, j), at(q1, j + 1), at(q0, j + 1));
            if (a - d).length() > 1e-7 {
                tri(mesh, a, b, d, nn);
            }
            if (b - c).length() > 1e-7 {
                tri(mesh, b, c, d, nn);
            }
            if j == 0 {
                mesh.push_edge(a.to_array(), b.to_array());
            }
        }
    }
    for q in &prof {
        for j in 0..seg {
            if q[0] > 1e-6 {
                mesh.push_edge(at(*q, j).to_array(), at(*q, j + 1).to_array());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_parse_print_and_round_trip() {
        let f = F::parse("width / 2 - (frame_width + 0.01) * 2").unwrap();
        let p = ParamMap::new()
            .with("width", ParamValue::Length(1.2))
            .with("frame_width", ParamValue::Length(0.04));
        assert!((f.eval(&p).unwrap() - (0.6 - 0.1)).abs() < 1e-9);
        let back = F::parse(&f.to_string()).unwrap();
        assert_eq!(back, f);
        let m = F::parse("max(-a, min(b, 3))").unwrap();
        assert_eq!(F::parse(&m.to_string()).unwrap(), m);
        let json: F = serde_json::from_str("1.5").unwrap();
        assert_eq!(json, F::c(1.5));
        let json: F = serde_json::from_str("{\"op\":\"param\",\"id\":\"w\"}").unwrap();
        assert_eq!(json, F::p("w"));
        assert!(F::parse("1 +").is_err());
    }

    #[test]
    fn prism_and_box_are_closed() {
        let mut m = TriangleMesh::empty();
        emit_prism(
            &mut m,
            &[vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]],
            Vec3::ZERO,
            Vec3::X,
            Vec3::Z,
            Vec3::Y,
            0.0,
            1.0,
        );
        let cut = apex_geometry::box_mesh([0.5, -1.0, 0.5], [2.0, 2.0, 2.0]);
        let r0 = crate::kroute::kbool(&m, &cut, BooleanOp::Subtract).expect("closed");
        assert!((apex_geometry::mesh_volume(&r0) - 0.75).abs() < 1e-4);
        assert!((apex_geometry::mesh_volume(&m) - 1.0).abs() < 1e-5);
        let mut r = TriangleMesh::empty();
        emit_revolve(
            &mut r,
            &[[0.5, 0.0], [1.0, 0.0], [1.0, 1.0], [0.5, 1.0]],
            Vec3::ZERO,
            Vec3::Y,
            Vec3::X,
            32,
            std::f64::consts::TAU,
        );
        let full = apex_geometry::mesh_volume(&r);
        assert!(full > 2.0);
        // A half turn is closed (capped) and holds half the volume.
        let mut h = TriangleMesh::empty();
        emit_revolve(
            &mut h,
            &[[0.5, 0.0], [1.0, 0.0], [1.0, 1.0], [0.5, 1.0]],
            Vec3::ZERO,
            Vec3::Y,
            Vec3::X,
            32,
            std::f64::consts::PI,
        );
        assert!((apex_geometry::mesh_volume(&h) - full / 2.0).abs() < 1e-3);
    }

    #[test]
    fn soften_drops_edges_and_smooths_shallow_creases_only() {
        // A ridge of 30° between two faces, and a 90° step at the far side.
        let mut mesh = TriangleMesh::empty();
        let up = Vec3::new(0.0, 1.0, 0.0);
        let tilt = Vec3::new(0.0, 0.866, 0.5);
        let side = Vec3::new(0.0, 0.0, 1.0);
        mesh.push_triangle(
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
            (up * 5.0).to_array(),
        );
        mesh.push_triangle(
            [0.0, 0.0, 0.0],
            [0.0, -0.577, 1.0],
            [1.0, 0.0, 0.0],
            (tilt * 5.0).to_array(),
        );
        mesh.push_triangle(
            [0.0, 0.0, -1.0],
            [1.0, 0.0, -1.0],
            [0.0, -1.0, -1.0],
            (side * 5.0).to_array(),
        );
        mesh.push_edge([0.0; 3], [1.0, 0.0, 0.0]);
        soften(&mut mesh);
        assert_eq!(mesh.edge_count(), 0);
        let n = |v: usize| Vec3::from_slice(&mesh.normals[v * 3..v * 3 + 3]);
        // Shared ridge corner: one normal for both faces, tag kept.
        assert!((n(0) - n(3)).length() < 1e-3, "{:?} {:?}", n(0), n(3));
        assert!((n(0).length() - 5.0).abs() < 1e-3);
        // Across the 90° step the first face keeps its own side.
        assert!(n(2).normalize().dot(side) < 0.5, "{:?}", n(2));
    }

    #[test]
    fn a_closed_path_fillets_the_seam_too() {
        let path = fillet_polyline(
            &[
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 0.0, 1.0],
                [0.0, 0.0, 1.0],
                [0.0, 0.0, 0.0],
            ],
            0.2,
        );
        let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        assert!(
            path.iter().all(|p| corners
                .iter()
                .all(|c| (p[0] - c[0]).hypot(p[2] - c[1]) > 0.05)),
            "a sharp corner survived {path:?}"
        );
        let (a, b) = (path[0], path[path.len() - 1]);
        assert!((a[0] - b[0]).hypot(a[2] - b[2]) < 1e-8, "path stays closed");
    }

    #[test]
    fn a_smooth_tip_does_not_split_the_fan() {
        let shape = Shape::Revolve {
            profile: vec![
                [F::c(0.0), F::c(0.0)],
                [F::c(0.4), F::c(0.0)],
                [F::c(0.0), F::c(0.6)],
            ],
            on: None,
            segments: 16,
            sketch: None,
            normal: None,
            axis: None,
            angle: None,
            smooth: true,
        };
        let frame = GenusFrame::from_yaw(Vec3::ZERO, 0.0);
        let (mesh, _) = shape_mesh(
            &shape,
            &ParamMap::new(),
            &frame,
            &|_| Ok([0.0; 3]),
            &|_| Err(GenusError::Other("no ref".into())),
            &|_| Err(GenusError::Other("no line".into())),
        )
        .expect("cone");
        let n_of = |i: u32| {
            let i = i as usize * 3;
            Vec3::new(mesh.normals[i], mesh.normals[i + 1], mesh.normals[i + 2])
        };
        // Every corner at the tip belongs to one smooth fan, so they share
        // one normal. A seed cluster leaves a seam where the fan wraps past 28°.
        let mut tip = Vec::new();
        for i in 0..mesh.vertex_count() {
            let y = mesh.positions[i * 3 + 1];
            let r = mesh.positions[i * 3].hypot(mesh.positions[i * 3 + 2]);
            if y > 0.59 && r < 0.02 {
                tip.push(n_of(i as u32));
            }
        }
        assert!(tip.len() >= 8, "tip corners {}", tip.len());
        let mut worst = 1.0_f32;
        for (i, a) in tip.iter().enumerate() {
            for b in tip.iter().skip(i + 1) {
                worst = worst.min(a.dot(*b));
            }
        }
        assert!(worst > 0.95, "tip normals split, worst dot {worst}");
    }

    #[test]
    fn a_fillet_cuts_the_corner_and_keeps_the_radius() {
        let path = fillet_polyline(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]], 0.2);
        assert!(
            path.iter().all(|p| {
                let d = ((p[0] - 1.0).powi(2) + p[2].powi(2)).sqrt();
                d > 0.05
            }),
            "the sharp corner survived {path:?}"
        );
        let mid = path
            .iter()
            .min_by(|p, q| {
                let dp = (p[0] - 0.941).hypot(p[2] - 0.059);
                let dq = (q[0] - 0.941).hypot(q[2] - 0.059);
                dp.total_cmp(&dq)
            })
            .copied()
            .unwrap();
        assert!(
            (mid[0] - 0.941).hypot(mid[2] - 0.059) < 0.03,
            "arc midpoint {mid:?}"
        );
        assert!((mid[1]).abs() < 1e-6);
    }

    #[test]
    fn smooth_revolve_shades_the_wall_and_keeps_the_rim() {
        let shape = Shape::Revolve {
            profile: vec![
                [F::c(0.0), F::c(0.0)],
                [F::c(0.5), F::c(0.0)],
                [F::c(0.5), F::c(1.0)],
                [F::c(0.0), F::c(1.0)],
            ],
            on: None,
            segments: 24,
            sketch: None,
            normal: None,
            axis: None,
            angle: None,
            smooth: true,
        };
        let frame = GenusFrame::from_yaw(Vec3::ZERO, 0.0);
        let (mesh, _) = shape_mesh(
            &shape,
            &ParamMap::new(),
            &frame,
            &|_| Ok([0.0; 3]),
            &|_| Err(GenusError::Other("no ref".into())),
            &|_| Err(GenusError::Other("no line".into())),
        )
        .expect("cylinder");
        let n_of = |i: u32| {
            let i = i as usize * 3;
            Vec3::new(mesh.normals[i], mesh.normals[i + 1], mesh.normals[i + 2])
        };
        let mut wall_varies = false;
        for tri in mesh.indices.chunks(3) {
            let (n0, n1) = (n_of(tri[0]), n_of(tri[1]));
            if n0.y.abs() < 0.2 && n0.dot(n1) < 0.999 {
                wall_varies = true;
                break;
            }
        }
        assert!(wall_varies, "wall triangles are still flat-shaded");
        // A cap vertex near the axis points up; a wall vertex points out.
        let mut cap = false;
        let mut wall = false;
        for i in 0..mesh.vertex_count() {
            let p = Vec3::new(
                mesh.positions[i * 3],
                mesh.positions[i * 3 + 1],
                mesh.positions[i * 3 + 2],
            );
            let n = n_of(i as u32);
            let radial = (p.x * p.x + p.z * p.z).sqrt();
            if p.y > 0.99 && radial < 0.2 && n.y > 0.9 {
                cap = true;
            }
            // The wall is one quad from the bottom rim to the top, so its
            // vertices sit on the rims and must stay horizontal there.
            if (p.y < 0.02 || p.y > 0.98) && (radial - 0.5).abs() < 0.02 && n.y.abs() < 0.2 {
                wall = true;
            }
        }
        assert!(cap && wall, "cap {cap} wall {wall}");
        // The rim is a crease. A faceted meridian down the wall is not.
        assert!(
            mesh.edge_count() < 80,
            "tessellation edges {}",
            mesh.edge_count()
        );
        assert!(mesh.edge_count() > 8, "missing rims {}", mesh.edge_count());
    }
}
