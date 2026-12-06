// The backplot core: the data contract from Rust (`types`), the render model per view (`model`), the orthographic
// camera (`camera`), picking and snapping (`pick`), the link to the editor (`link`), the caliper's numbers
// (`measure`) and the Canvas 2D renderer (`render`). Pure and DOM-free: the panel wires events and a <canvas> to it.

export * from './types';
export {
  buildModel,
  groupOfDrawable,
  machineToModel,
  modelToMachine,
  planeAxes,
  GROUP_ARC,
  GROUP_COUNT,
  GROUP_FEED,
  GROUP_RAPID,
  type BackplotModel,
  type Bounds,
  type ModelCentres,
  type ModelOptions,
  type ModelPoints,
} from './model';
export {
  boundsCentre,
  createCamera,
  fit,
  pan,
  project,
  projectionOf,
  rotate,
  rotationOf,
  sameCamera,
  standardView,
  unproject,
  unprojectOnPlane,
  zoomAt,
  STANDARD_VIEWS,
  type Camera,
  type StandardView,
} from './camera';
export {
  buildPickIndex,
  pickIndex,
  pickPiece,
  pickSegment,
  snap,
  type PickHit,
  type PickIndex,
  type PickOptions,
  type SnapKind,
  type SnapResult,
} from './pick';
export { highlightForLine, lineForSegment, linkIndex, type LineHighlight, type LinkIndex } from './link';
export { formatLength, measure, type Measurement, type MeasureOptions } from './measure';
export {
  draw,
  resolveStyle,
  DEFAULT_STYLE,
  type BackplotStyle,
  type DrawOptions,
  type DrawStats,
  type RenderContext,
} from './render';
