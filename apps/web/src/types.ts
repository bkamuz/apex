export type Vec3 = [number, number, number];

/** Mirrors `PlacementKind` in apex-core. */
export type PlacementKind =
  | 'point'
  | 'two_point'
  | 'three_point_arc'
  | 'polyline'
  | 'path'
  | 'free';

/** Mirrors `ParamKind` in apex-core. */
export type ParamKind =
  | 'length'
  | 'angle'
  | 'number'
  | 'bool'
  | 'text'
  | 'choice'
  | 'profile'
  | 'reference';

export type ReferenceKind = 'point' | 'plane';

/** Whether a parameter lives on the profile/component type or on one element. */
export type ParamBinding = 'type' | 'instance';

/** Values are bare scalars; the spec says how to interpret them. */
export type ParamValue = number | boolean | string;

export interface ParamSpecDto {
  id: string;
  label: string;
  kind: ParamKind;
  /** Present when `kind` is `choice` or `profile`. */
  options?: string[];
  default: ParamValue;
  min?: number;
  max?: number;
  unit?: string;
  /** Omitted in JSON means instance, matching the core default. */
  binding?: ParamBinding;
  /** Display group (editor / inspector section), e.g. `dimensions`. */
  group?: string;
  /** Computed param: the formula its value always follows. */
  formula?: string;
}

/** Mirrors `Expr` in apex-core. */
export type ExprDto =
  | { op: 'const'; value: number }
  | { op: 'param'; id: string }
  | { op: 'add' | 'sub' | 'mul' | 'div' | 'min' | 'max'; lhs: ExprDto; rhs: ExprDto }
  | { op: 'neg'; value: ExprDto }
  | { op: 'cmp'; cmp: 'lt' | 'le' | 'gt' | 'ge' | 'eq' | 'ne'; lhs: ExprDto; rhs: ExprDto }
  | { op: 'and' | 'or'; lhs: ExprDto; rhs: ExprDto }
  | { op: 'not'; value: ExprDto }
  | { op: 'if'; cond: ExprDto; then: ExprDto; otherwise: ExprDto };

/**
 * A genus formula: a number or formula text over param ids
 * (`width / 2`, `if(vent, 0.6, 0)`, `width > 1 and not vent`).
 */
export type GenusFormula = number | string;
export type GenusVec3 = [GenusFormula, GenusFormula, GenusFormula];
export type GenusAxis = 'x' | 'y' | 'z';

/** Mirrors `RefGeom` in apex-core (genus reference geometry). */
export type GenusRefDto =
  | { id: string; ref: 'point'; at: GenusVec3 }
  | { id: string; ref: 'line'; from: GenusVec3; to: GenusVec3 }
  | { id: string; ref: 'plane'; origin: GenusVec3; normal?: GenusAxis }
  | { id: string; ref: 'polyline'; points: GenusVec3[] };

export type GenusVec2 = [GenusFormula, GenusFormula];

/**
 * Mirrors `SketchItem` in apex-core: one drawn element in a sketch plane
 * (2D plane coordinates; `ref.<id>` formulas lock a coordinate to a ref).
 */
export type GenusSketchItemDto =
  | { kind: 'line'; a: GenusVec2; b: GenusVec2 }
  /** `bulge` = tan(sweep / 4), positive counter-clockwise. */
  | { kind: 'arc'; a: GenusVec2; b: GenusVec2; bulge: GenusFormula }
  | { kind: 'rect'; a: GenusVec2; b: GenusVec2 }
  /** Opposite corners `a`, `b`; `radius` 0 is a sharp rectangle. */
  | { kind: 'round_rect'; a: GenusVec2; b: GenusVec2; radius: GenusFormula }
  | { kind: 'circle'; c: GenusVec2; r: GenusFormula };

/** Mirrors `Shape` in apex-core. */
export type GenusShapeDto =
  | { shape: 'box'; min: GenusVec3; max: GenusVec3 }
  | {
      shape: 'prism';
      normal?: GenusAxis;
      on?: string;
      loops?: GenusVec2[][];
      /** Drawn outline (replaces `loops`). */
      sketch?: GenusSketchItemDto[];
      depth: [GenusFormula, GenusFormula];
      /** Curved faces shade as one surface. Sharp corners stay crisp. */
      smooth?: boolean;
    }
  | {
      shape: 'revolve';
      profile?: GenusVec2[];
      on?: string;
      segments?: number;
      sketch?: GenusSketchItemDto[];
      /** Sketch plane (with `axis`). */
      normal?: GenusAxis;
      /** A `line` ref to revolve about. */
      axis?: string;
      /** Degrees; default 360. */
      angle?: GenusFormula;
      /** Curved faces shade as one surface. The silhouette still needs `segments`. */
      smooth?: boolean;
    }
  | {
      shape: 'sweep';
      /** Closed loops (outline, then holes): x across the path, y up. */
      profile?: GenusVec2[][];
      /** Drawn profile in the `normal` plane, around the path start. */
      sketch?: GenusSketchItemDto[];
      normal?: GenusAxis;
      /** A `line` / `polyline` ref, or an inline `path`. */
      along?: string;
      path?: GenusVec3[];
      /** Fillet radius at path corners. Empty or 0 keeps a sharp miter. */
      bend?: GenusFormula;
      /** Curved faces shade as one surface. Sharp corners stay crisp. */
      smooth?: boolean;
    }
  | { shape: 'opening_part'; part?: 'frame' | 'infill' | 'all' };

/** Mirrors `CutTargets` in apex-core. */
export interface GenusCutTargetsDto {
  host?: boolean;
  /** Category filter; `[]` = any neighbour. Omitted = no neighbours. */
  neighbours?: string[];
  self?: boolean;
}

/** Mirrors `PlanRep` in apex-core. Omitted = `auto`. */
export type GenusPlanRepDto =
  | { show: 'auto' }
  | { show: 'hidden' }
  | { show: 'symbol'; lines: [GenusFormula, GenusFormula, GenusFormula, GenusFormula][] };

interface GenusItemBase {
  id: string;
  /** Show condition: built only while truthy. */
  visible?: GenusFormula;
  plan?: GenusPlanRepDto;
}

/** Mirrors `BodyItem` in apex-core. */
export type GenusBodyItemDto =
  | (GenusItemBase & GenusShapeDto & { item: 'solid'; glass?: boolean; material?: string })
  | (GenusItemBase & GenusShapeDto & { item: 'cut'; targets?: GenusCutTargetsDto })
  | (GenusItemBase & {
      item: 'nested';
      genus: string;
      species?: string;
      at?: string;
      offset?: GenusVec3;
      rotation?: GenusFormula;
      params?: Record<string, GenusFormula>;
      /** Mirror the child across its local YZ plane (left ↔ right). */
      mirror?: boolean;
    });

/** Mirrors `GenusDim` in apex-core. */
export interface GenusDimDto {
  id: string;
  from: string;
  to: string;
  axis?: GenusAxis;
  param?: string;
  /** Not changed by dragging; its params are held while others flex. */
  locked?: boolean;
}

/** Mirrors `GenusPlacement` in apex-core. */
export type GenusPlacementDto =
  | { kind: 'point' }
  | { kind: 'line' }
  | { kind: 'host'; categories: string[] };

/** Mirrors `GenusDef` in apex-core (the universal genus body). */
export interface GenusDefDto {
  extends?: string;
  placement?: GenusPlacementDto;
  refs?: GenusRefDto[];
  body: GenusBodyItemDto[];
  dims?: GenusDimDto[];
  remove?: string[];
}

/** `preview_genus` result (genus coordinates, metres). */
export type GenusPreviewDto =
  | { ok: false; error: string }
  | {
      ok: true;
      id: string;
      placement?: GenusPlacementDto;
      params: (ParamSpecDto & { value: ParamValue })[];
      refs: { id: string; kind: GenusRefDto['ref']; points: [number, number, number][]; normal?: GenusAxis }[];
      dims: {
        id: string;
        from: string;
        to: string;
        a: [number, number, number];
        b: [number, number, number];
        value: number;
        param?: string;
        locked?: boolean;
      }[];
      solids: { path: string; glass: boolean; material: string | null; plan: 'auto' | 'hidden'; mesh: GenusMeshDto }[];
      cuts: { path: string; targets: GenusCutTargetsDto; mesh: GenusMeshDto }[];
      lines: GenusMeshDto;
      plan_lines: [[number, number, number], [number, number, number]][];
      mesh: GenusMeshDto;
      warnings: string[];
      /** Booleans still waiting on the exact kernel (mesh stand-ins shown). */
      pending?: number;
    };

export interface GenusMeshDto {
  positions: number[];
  normals: number[];
  indices: number[];
  edges: number[];
}

/** Mirrors `ProfileSpec` in apex-core. */
export type ProfileSpecDto =
  | { shape: 'rectangle'; width: ExprDto; height: ExprDto }
  | { shape: 'hollow_rectangle'; width: ExprDto; height: ExprDto; wall: ExprDto }
  | { shape: 'circle'; radius: ExprDto; segments?: number }
  | { shape: 'hollow_circle'; radius: ExprDto; wall: ExprDto; segments?: number }
  | { shape: 'polygon'; points: [ExprDto, ExprDto][] }
  | { shape: 'named'; id: string }
  | { shape: 'from_param'; param: string }
  | { shape: 'from_placement' };

/** Mirrors `PlacementOptions` in apex-core. */
export interface PlacementOptionsDto {
  min_points?: number;
  closed?: boolean;
  /** Default true — MEP 3D routes set false. */
  seat_on_level?: boolean;
}

/** Mirrors `HostCutSpec` in apex-core. */
export interface HostCutSpecDto {
  host_categories: string[];
}

/** Mirrors `FrameSource` in apex-core. */
export type FrameSourceDto =
  | { from: 'work_plane' }
  | { from: 'placement_curve'; t: ExprDto }
  | { from: 'ref'; id: string }
  | { from: 'ref_param'; param: string; t?: ExprDto };

/** Mirrors sweep justification in apex-geometry. */
export type JustificationDto = 'center' | 'base_center' | 'top_center';

/** Mirrors `GeometryRecipe` in apex-core. */
export type GeometryRecipeDto =
  | {
      op: 'sweep';
      profile: ProfileSpecDto;
      justification?: JustificationDto;
      start_offset?: ExprDto;
      end_offset?: ExprDto;
    }
  | {
      op: 'extrude';
      profile: ProfileSpecDto;
      frame?: FrameSourceDto;
      height: ExprDto;
    }
  | { op: 'group'; steps: GeometryRecipeDto[] }
  | { op: 'custom'; builder_id: string };

/** A reusable section: shape plus type/instance parameters. */
export interface ProfileTypeDto {
    id: string;
    display_name: string;
    category: string;
    params: ParamSpecDto[];
    spec: ProfileSpecDto;
    type_values: Record<string, ParamValue>;
    formulas?: Record<string, ExprDto>;
    /** Mouse-drawn outline. When present the core compiles it into `spec`. */
    sketch?: ProfileSketchDto;
}

export interface SketchDimensionDto {
    edge: number;
    param: string;
}

export type SketchConstraintDto =
  | { kind: 'equal_length'; edges: number[]; param: string }
  | { kind: 'horizontal'; edge: number }
  | { kind: 'vertical'; edge: number };

export interface ProfileSketchDto {
    vertices: [number, number][];
    dimensions?: SketchDimensionDto[];
    constraints?: SketchConstraintDto[];
    /** Inner loops (holes), fixed geometry in profile XY. */
    holes?: [number, number][][];
}

export interface ProfilePreviewDto {
  outer: [number, number][];
  holes: [number, number][][];
}

/** A component definition as published by the core. Drives toolbar and inspector. */
export interface ComponentDto {
  id: string;
  display_name: string;
  category: string;
  source: 'built_in' | 'visual' | { module: { id: string } };
  placement: PlacementKind;
  placement_options?: PlacementOptionsDto;
  params: ParamSpecDto[];
  recipe: GeometryRecipeDto;
  host_cut?: HostCutSpecDto | null;
  level_height_params?: string[];
  ifc_entity?: string | null;
  /** Opt into universal path joins (corner miters / T-junctions). */
  joinable?: boolean;
  /** Double-click enters viewport sub-element edit (control points). */
  viewport_edit?: boolean;
  /** Mandatory in core; what the element type is for. */
  descriptor?: import('./descriptor').Descriptor;
  /** Opening genera (doors, windows): parametric frame/sash/leaf recipe. */
  opening?: OpeningRecipeDto | null;
  /** Typed genera: the type new instances get. */
  default_species?: string | null;
  /** Universal genus body (params stay in `params`). */
  genus?: GenusDefDto | null;
}

/** Mirrors `OpeningRecipe` in apex-core; every number is an `Expr`. */
export interface OpeningRecipeDto {
  width?: ExprDto;
  height?: ExprDto;
  sill?: ExprDto;
  arch_rise?: ExprDto;
  frame_width?: ExprDto;
  frame_depth?: ExprDto | null;
  threshold?: boolean;
  columns?: ExprDto;
  rows?: ExprDto;
  mullion_width?: ExprDto;
  transom_height?: ExprDto;
  infill?: 'glass' | 'leaf';
  sash_width?: ExprDto;
  sash_depth?: ExprDto;
  bars_x?: ExprDto;
  bars_y?: ExprDto;
  bar_width?: ExprDto;
  leaf_thickness?: ExprDto;
  plan_symbol?: 'window' | 'swing' | 'none';
  generator?: string | null;
}

/** A species of a genus (`list_genus_species`). */
export interface SpeciesDto {
  id: string;
  genus: string;
  name: string;
  values: Record<string, ParamValue>;
  default: boolean;
  instances: number;
}

export interface ElementDto {
  id: string;
  name: string;
  component_id: string;
  category: string;
  /** The element's own level. */
  level_id: string;
  /** The level it actually sits on, following parent inheritance. */
  effective_level_id: string;
  /** The element this one is attached to, if any. */
  parent_id?: string | null;
  /** Direct children, so the tree needs no second call. */
  child_ids: string[];
  /** The picks that defined this element; one draggable handle each. */
  anchors: Vec3[];
  /** Tessellated centerline for host snapping (arcs densified). */
  path?: Vec3[];
  length?: number | null;
  params: Record<string, ParamValue>;
  profile_id?: string | null;
  type_values?: Record<string, ParamValue>;
  /** Path-join sweep extensions (metres). */
  join_start?: number;
  join_end?: number;
}

export interface ElementListDto {
  id: string;
  name: string;
  component_id: string;
  category: string;
  pick_id: number;
  level_id: string;
  effective_level_id: string;
  parent_id?: string | null;
  profile_id?: string | null;
  /** `lawn` / `path` / `gravel` / `paved` / `driveway` on site surfaces. */
  surface_kind?: string | null;
}

export interface ReferenceDto {
  id: string;
  name: string;
  kind: ReferenceKind;
  level_id: string;
  anchors: Vec3[];
  gizmo_segments: Vec3[];
  origin?: Vec3;
  normal?: Vec3;
  offset?: number;
}

export interface RoomDetectReportDto {
  created: number;
  loops_found: number;
}

export interface GridAxisLabelDto {
  position: Vec3;
  text: string;
}

export interface GridAxisDto {
  id: string;
  name: string;
  level_id: string;
  anchors: Vec3[];
  line_segments: Vec3[];
  bubble_segments: Vec3[];
  labels: GridAxisLabelDto[];
  params: Record<string, ParamValue>;
  param_specs: ParamSpecDto[];
}

export interface ConstructionLineDto {
  id: string;
  name: string;
  level_id: string;
  anchors: Vec3[];
  line_segments: Vec3[];
  labels: GridAxisLabelDto[];
  params: Record<string, ParamValue>;
  param_specs: ParamSpecDto[];
}

export interface SectionCutDto {
  id: string;
  name: string;
  level_id: string;
  anchors: Vec3[];
  line_segments: Vec3[];
  fill_segments: Vec3[];
  labels: GridAxisLabelDto[];
  params: Record<string, ParamValue>;
  param_specs: ParamSpecDto[];
}

export interface SpaceDto {
  id: string;
  name: string;
  level_id: string;
  anchors: Vec3[];
  line_segments: Vec3[];
  labels: GridAxisLabelDto[];
  params: Record<string, ParamValue>;
  param_specs: ParamSpecDto[];
}

/** Linked DXF (etc.) plan underlay — non-editable reference overlay. */
export interface PlanUnderlayDto {
  id: string;
  name: string;
  source_name: string;
  visible: boolean;
  locked: boolean;
  opacity: number;
  origin_x: number;
  origin_z: number;
  rotation: number;
  scale: number;
  elevation: number;
  line_segments: Vec3[];
  polyline_count: number;
  params: Record<string, ParamValue>;
  param_specs: ParamSpecDto[];
}

export interface LevelDto {
  id: string;
  name: string;
  elevation: number;
}

export type DetailLevel = 'coarse' | 'medium' | 'fine';
export type EdgeStyle = 'hidden' | 'simple' | 'detailed';
export type StoredProjection = 'perspective' | 'orthographic';
export type PaperSize = 'A4' | 'A3' | 'A2' | 'A1' | 'A0' | 'custom';
export type PaperOrientation = 'portrait' | 'landscape';

export interface StoredCameraDto {
  target: Vec3;
  distance: number;
  yaw: number;
  pitch: number;
}

export type ViewKindDto =
  | {
      kind: 'plan';
      level_id: string;
      cut_height: number;
      view_range_top: number;
      view_range_bottom: number;
    }
  | {
      kind: 'three_d';
      camera: StoredCameraDto;
      projection: StoredProjection;
    }
  | {
      kind: 'section';
      section_cut_id: string;
      camera: StoredCameraDto;
    };

export interface ViewSettingsDto {
  scale: number;
  category_visible: Record<string, boolean>;
  detail_level: DetailLevel;
  edge_style: EdgeStyle;
}

export interface ViewDto {
  id: string;
  name: string;
  type_label: string;
  kind: ViewKindDto;
  settings: ViewSettingsDto;
}

export interface SheetViewportDto {
  id: string;
  view_id: string;
  center_x_mm: number;
  center_y_mm: number;
  width_mm: number;
  height_mm: number;
  anchor_x_m?: number;
  anchor_z_m?: number;
  camera?: StoredCameraDto | null;
  lock_navigation?: boolean;
  /** Normalized crop ring (u,v) within frame; default full rectangle. */
  crop_polygon?: CropUvDto[];
}

export type CropUvDto = [number, number];

export interface ViewAnnotationDto {
  id: string;
  view_id: string;
  category: string;
  kind: ViewAnnotationKindDto;
  line_segments: Vec3[];
  labels: GridAxisLabelDto[];
}

export type ViewAnnotationKindDto =
  | {
      kind: 'linear_dimension';
      a: AnnotationAnchorDto;
      b: AnnotationAnchorDto;
      offset: number;
    }
  | { kind: 'text_note'; position: AnnotationAnchorDto; text: string }
  | {
      kind: 'leader_tag';
      head: AnnotationAnchorDto;
      tail: AnnotationAnchorDto;
      text: string;
    };

export type AnnotationAnchorDto =
  | { kind: 'world'; point: Vec3 }
  | { kind: 'element_anchor'; element_id: string; anchor_index: number }
  | { kind: 'grid_axis_end'; grid_axis_id: string; end: 'start' | 'end' };

export interface VectorLine2dDto {
  layer: string;
  a: [number, number];
  b: [number, number];
}

export interface VectorText2dDto {
  layer: string;
  position: [number, number];
  height: number;
  text: string;
  /** Centre the text on `position` (room tags, grid bubbles). */
  centered?: boolean;
}

export interface VectorFill2dDto {
  layer: string;
  ring: [number, number][];
}

export interface VectorDimension2dDto {
  layer: string;
  extension_a: [number, number];
  extension_b: [number, number];
  dim_a: [number, number];
  dim_b: [number, number];
  text_position: [number, number];
  text: string;
}

export interface VectorDrawing2d {
  units: 'metres' | 'millimetres';
  scale_denominator: number;
  lines: VectorLine2dDto[];
  texts: VectorText2dDto[];
  dimensions: VectorDimension2dDto[];
  fills?: VectorFill2dDto[];
}

export interface SheetDto {
  id: string;
  number: string;
  name: string;
  paper: PaperSize;
  orientation: PaperOrientation;
  custom_width_mm?: number;
  custom_height_mm?: number;
  width_mm: number;
  height_mm: number;
  viewports: SheetViewportDto[];
}

export interface MeshDto {
  positions: Float32Array | number[];
  normals: Float32Array | number[];
  indices: Uint32Array | number[];
  edge_positions: Float32Array | number[];
}

export interface SceneDto {
  positions: Float32Array | number[];
  normals: Float32Array | number[];
  indices: Uint32Array | number[];
  pick_ids: Float64Array | number[];
  edge_positions?: Float32Array | number[];
  /** Light secondary lines (terrain minor contours). */
  minor_edge_positions?: Float32Array | number[];
  elements: ElementListDto[];
  references?: ReferenceDto[];
  grid_axes?: GridAxisDto[];
  construction_lines?: ConstructionLineDto[];
  section_cuts?: SectionCutDto[];
  spaces?: SpaceDto[];
  underlays?: PlanUnderlayDto[];
  views?: ViewDto[];
  sheets?: SheetDto[];
  view_annotations?: ViewAnnotationDto[];
  /** Door swing / window glazing segment pairs on the active level. */
  plan_symbols?: Vec3[];
  /** Pick id of the element that draws each plan symbol segment (one per point pair). */
  plan_symbol_picks?: number[];
  levels: LevelDto[];
  active_level_id: string | null;
  version: number;
  selected_ids: string[];
  /** Primary / first selected id; null when empty. */
  selected_id: string | null;
  selected_ref_id?: string | null;
  selected_grid_axis_id?: string | null;
  selected_construction_line_id?: string | null;
  selected_section_cut_id?: string | null;
  selected_space_id?: string | null;
  selected_underlay_id?: string | null;
  can_undo?: boolean;
  can_redo?: boolean;
  fit_bounds_min?: Vec3 | null;
  fit_bounds_max?: Vec3 | null;
  room_detect_report?: RoomDetectReportDto | null;
}

/** A slab's sub-element shape: Z offsets per vertex, interior points, creases. */
export interface SlabShapeDto {
  z: number[];
  /** Interior points: [x, z, dz]. */
  points: [number, number, number][];
  /** Crease index pairs: boundary vertices first, then points. */
  creases: [number, number][];
}

export interface SlabShapeHandleDto {
  kind: 'vertex' | 'point';
  index: number;
  crease_index: number;
  position: Vec3;
  offset: number;
}

export interface SlabShapeInfoDto {
  shape: SlabShapeDto;
  handles: SlabShapeHandleDto[];
  creases: [Vec3, Vec3][];
  thickness: number;
}
