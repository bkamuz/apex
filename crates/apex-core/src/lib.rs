//! Apex document model: elements, levels, and change notifications.

mod annotation;
mod builders;
mod component;
mod construction_line;
mod descriptor;
mod document;
mod dxf_export;
mod dxf_import;
mod element;
mod expr;
mod genus;
mod genus_body;
mod genus_sketch;
mod grid_axis;
mod history;
mod ifc_mesh;
mod kroute;
mod level;
mod param;
mod park_components;
mod path_join;
mod path_snap;
mod path_stretch;
mod placement;
mod plan_symbols;
mod plan_underlay;
mod project;
mod project_view_annotations;
mod project_views;
mod reference;
mod registry;
mod render3d;
mod room_detect;
mod section_cut;
mod sheet;
mod sheet_scale;
mod sketch;
mod space;
mod svg_export;
mod vector_export;
mod view;
mod view_annotation;
mod viewport_crop;

pub use annotation::{AnnotationLabel, PlanAnnotation};
pub use component::{
    evaluate_recipe, ComponentDefinition, ComponentSource, DefinitionError, EvaluatedLight,
    FrameSource, GeometryRecipe, HostCutSpec, LightEmission, MeshBuilder, ModuleId,
    PlacementOptions, ProfileId, ProfileLibrary, ProfileSpec, ProfileType, RecipeContext,
    RecipeError,
};
pub use construction_line::{
    construction_line_param_specs, ConstructionLine, ConstructionLineError, ConstructionLineId,
    ConstructionLineLibrary, ConstructionLineOverlay,
};
pub use descriptor::{
    param_json_schema, params_json_schema, Descriptor, DescriptorExample, PublishedDescriptor,
    DEFAULT_UNITS,
};
pub use document::{Document, DocumentChange, DocumentChangeKind, ElementSceneEntry, SceneBuffers};
pub use dxf_export::drawing_to_dxf;
pub use dxf_import::{
    parse_dxf_r12, DxfImportError, ParsedDxf, ParsedPolyline, MAX_DXF_BYTES, MAX_UNDERLAY_SEGMENTS,
};
pub use element::{ComponentId, Element, ElementId};
pub use expr::{truthy, CmpOp, Expr, ExprError};
pub use genus::{
    build_opening, emit_opening, OpeningGenerator, OpeningGeometry, OpeningInfill, OpeningPart,
    OpeningPlanSymbol, OpeningRecipe, Species, SPECIES_PARAM,
};
pub use genus_body::{
    build_genus, check_nesting, emit_prism, eval_dims, eval_refs, with_injected, Axis, BodyItem,
    BodyKind, BuildInput, CutTargets, DimOut, GenusBuild, GenusCut, GenusDef, GenusDim, GenusError,
    GenusFrame, GenusPlacement, GenusSolid, OpeningPartKind, PlanRep, RefGeom, RefKind, RefOut,
    Shape, F as Formula, HOST_DEPTH_PARAM, LENGTH_PARAM, MAX_NESTING, OPENING_FRAME_GENUS,
    OPENING_INFILL_GENUS,
};
pub use grid_axis::{
    grid_axis_param_specs, GridAxis, GridAxisError, GridAxisId, GridAxisLibrary, GridAxisOverlay,
};
pub use history::History;
pub use ifc_mesh::{
    decode_ifc_mesh_json, encode_ifc_mesh_json, encode_ifc_mesh_param, ifc_mesh_from_params,
    IFC_MESH_COMPONENT,
};
pub use level::{Level, LevelId};
pub use param::{ParamBinding, ParamError, ParamId, ParamKind, ParamMap, ParamSpec, ParamValue};
pub use path_join::{
    joinable_segment, peers_for, plan_joins, profile_half_width, JoinUpdate, JoinableSegment,
    PATH_JOIN_SNAP,
};
pub use path_snap::{
    collect_element_snap_geometry, collect_joinable_snap_targets, curve_control_points,
    geometry_from_placement, nearest_element_snap, nearest_snap_target, snap_points_on_curve,
    snap_segments_on_curve, ElementSnapGeometry, PathSnapKind, PathSnapTarget, SnapSegment,
    PLACEMENT_SNAP,
};
pub use path_stretch::{
    apply_endpoint_vertex_moves, apply_vertex_moves, closest_on_curve, placement_vertex_moves,
    plan_stretch_from_edit, plan_stretch_translate, remap_curve_endpoints, tip_on_host_midspan,
    translate_moves, StretchUpdate, STRETCH_SNAP,
};
pub use placement::{Placement, PlacementError, PlacementKind};
pub use plan_symbols::{opening_plan_symbols, plan_symbols_by_element};
pub use plan_underlay::{
    plan_underlay_param_specs, PlanUnderlay, PlanUnderlayError, PlanUnderlayId,
    PlanUnderlayLibrary, UnderlayPolyline,
};
pub use project::commands::{
    annotation_descriptors, api_catalog, command_descriptors, component_catalog, conventions,
    query_descriptors, Command, CommandError, Query,
};
pub use project::kernel::{ExternalKernel, KernelJob, KernelResult, KernelStatus};
pub use project::ProjectSnapshot;
pub use project::{boolean_params, PathAnchorPreview, Project, ShapeHandle, ShapeInfo, SlabShape};
pub use project::{element_build_ms, element_builds, run_job_chain};
pub use reference::{
    RefId, Reference, ReferenceError, ReferenceFilter, ReferenceKind, ReferenceLibrary,
};
pub use registry::{builtin_components, ComponentRegistry, GenusPreview, RegistryError};
pub use room_detect::{detect_room_polygons, wall_centerline_segments, ENDPOINT_SNAP};
pub use section_cut::{
    section_cut_param_specs, SectionCut, SectionCutError, SectionCutId, SectionCutLibrary,
    SectionCutOverlay,
};
pub use sheet::{
    PaperOrientation, PaperSize, Sheet, SheetError, SheetId, SheetLibrary, SheetViewport,
    SheetViewportId,
};
pub use sheet_scale::{
    map_view_drawing_to_sheet_mm, mm_per_model_metre, model_metres_to_paper_mm, plan_bounds_center,
    viewport_size_mm_for_bounds, PAPER_TEXT_HEIGHT_MM, STANDARD_VIEW_SCALES,
};
pub use sketch::{ProfileSketch, SketchConstraint, SketchDimension, SketchError};
pub use space::{
    space_is_auto, space_param_specs, Space, SpaceError, SpaceId, SpaceLibrary, SpaceOverlay,
};
pub use svg_export::drawing_to_svg;
pub use vector_export::{
    mesh_section_loops, ExportUnits, VectorDimension2d, VectorDrawing2d, VectorLine2d, VectorText2d,
};
pub use view::{
    DetailLevel, EdgeStyle, StoredCamera, StoredProjection, View, ViewError, ViewId, ViewKind,
    ViewLibrary, ViewSettings,
};
pub use view_annotation::{
    AnnotationAnchor, GridAxisEnd, ViewAnnotation, ViewAnnotationError, ViewAnnotationId,
    ViewAnnotationKind, ViewAnnotationLibrary, ViewAnnotationOverlay,
};
pub use viewport_crop::{
    clip_segment_to_polygon, default_crop_polygon_uv, normalize_crop_polygon, point_in_polygon,
    CropError,
};

/// Geometry primitives the document is expressed in, re-exported for convenience.
pub use apex_geometry::{Curve, Frame, GeometryError, Justification, Profile, TriangleMesh};
