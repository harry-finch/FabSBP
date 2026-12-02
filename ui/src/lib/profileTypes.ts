// Types TypeScript strictement alignés sur `crates/fabsbp-profile` et
// `crates/fabsbp-daemon/src/profile_store.rs` (`M9.3` / `R-025`).

export type ZSurface = 'stock_top' | 'spoilboard';
export type ZMethod = 'motorized_z_plate' | 'manual_shim_or_paper';
export type PostProbeRetract = 'safe_z' | 'top_limit_switch';
export type SpindleKind = 'vfd' | 'relay_router' | 'manual_router';
export type DustMode = 'manual' | 'output_relay' | 'input_feedback' | 'relay_with_feedback';
export type AxisName = 'X' | 'Y' | 'Z';
export type WorkflowSequenceKind = 'pre_job' | 'tool_change' | 'post_job';

export type MeasuredValueDto<T> =
  | { status: 'confirmed'; value: T }
  | { status: 'placeholder'; value: T; note: string };

export type ProfileLifecycleDto =
  | { stage: 'draft' }
  | { stage: 'configured' }
  | { stage: 'software_validated' }
  | { stage: 'physically_validated'; protocol_ref: string; validated_on: string };

export type XyOriginStrategyDto =
  | { kind: 'stock_front_left' }
  | { kind: 'fixed_stop'; stop_id: string }
  | { kind: 'custom_workpoint' };

export type WorkflowActionDto =
  | { action: 'verify_homing_xy' }
  | { action: 'verify_xy_origin' }
  | { action: 'establish_z_reference'; method: ZMethod }
  | { action: 'confirm_tool_and_fixtures' }
  | { action: 'operator_confirmation'; prompt: string }
  | { action: 'start_dust_extraction' }
  | { action: 'stop_dust_extraction' }
  | { action: 'start_spindle_vfd' }
  | { action: 'stop_spindle_vfd' }
  | { action: 'safe_retract_z' }
  | { action: 'retract_z_to_top_switch' }
  | { action: 'move_to_park' }
  | { action: 'move_to_tool_change_position' };

export type WorkflowStepStatusDto =
  | { state: 'pending' }
  | { state: 'satisfied' }
  | { state: 'blocked'; reason: string }
  | { state: 'invalidated'; reason: string };

export interface WorkflowStepDto {
  index: number;
  action_kind: string;
  title: string;
  detail: string;
  required_authority: string;
  diagram_kind: 'axes' | 'xy_origin' | 'z_reference' | 'z_plate' | null;
  status: WorkflowStepStatusDto;
  executed_at_ms: number | null;
}

export interface WorkflowLogEntryDto {
  timestamp_ms: number;
  sequence: string;
  step_index: number | null;
  action: string;
  detail: string;
}

export interface WorkflowSnapshotDto {
  pre_job_steps: WorkflowStepDto[];
  tool_change_steps: WorkflowStepDto[];
  post_job_steps: WorkflowStepDto[];
  pre_job_ready: boolean;
  post_probe_retract: PostProbeRetract;
  recent_log: WorkflowLogEntryDto[];
}

export interface ZPlateConfigDto {
  enabled: boolean;
  thickness_mm: MeasuredValueDto<number>;
  input_pin: MeasuredValueDto<number>;
  approach_feed_mm_min: MeasuredValueDto<number>;
}

export interface DustExtractionConfigDto {
  wired: boolean;
  mode: DustMode;
  output_pin: MeasuredValueDto<number> | null;
  input_pin: MeasuredValueDto<number> | null;
  spinup_delay_seconds: number;
}

export interface FixedStopDto {
  id: string;
  label: string;
  x_mm: MeasuredValueDto<number>;
  y_mm: MeasuredValueDto<number>;
}

export interface MachineProfileDto {
  format_version: number;
  id: string;
  name: string;
  revision: number;
  lifecycle: ProfileLifecycleDto;
  capabilities: {
    controller_family: string;
    envelope_mm: {
      x_max_mm: MeasuredValueDto<number>;
      y_max_mm: MeasuredValueDto<number>;
      z_travel_mm: MeasuredValueDto<number>;
    };
    motion_limits: {
      max_cut_feed_xy: MeasuredValueDto<number>;
      max_cut_feed_z: MeasuredValueDto<number>;
      max_jog_xy: MeasuredValueDto<number>;
      max_jog_z: MeasuredValueDto<number>;
    };
    spindle: {
      kind: SpindleKind;
      min_rpm: MeasuredValueDto<number>;
      max_rpm: MeasuredValueDto<number>;
      warmup_seconds: number;
      speed_controlled_by_software: boolean;
      start_output_pin: MeasuredValueDto<number> | null;
    };
  };
  workshop: {
    homing: {
      x_has_switch: boolean;
      y_has_switch: boolean;
      z_has_switch: boolean;
      x_input_pin: MeasuredValueDto<number> | null;
      y_input_pin: MeasuredValueDto<number> | null;
      z_input_pin: MeasuredValueDto<number> | null;
    };
    z_plate: ZPlateConfigDto | null;
    dust_extraction: DustExtractionConfigDto;
    park_position_mm: { x: number; y: number; z: number } | null;
    tool_change_position_mm: { x: number; y: number; z: number } | null;
    fixed_stops: FixedStopDto[];
  };
  workflow: {
    guided_setup_by_default: boolean;
    require_xy_homing: boolean;
    default_xy_origin: XyOriginStrategyDto;
    default_z_surface: ZSurface;
    default_z_method: ZMethod;
    post_probe_retract: PostProbeRetract;
    pre_job_actions: WorkflowActionDto[];
    tool_change_actions: WorkflowActionDto[];
    post_job_actions: WorkflowActionDto[];
  };
}

export interface ProfileDiagnosticDto {
  code: string;
  field: string;
  message: string;
}

export interface ProfileValidationDto {
  is_valid: boolean;
  errors: ProfileDiagnosticDto[];
  placeholder_fields: string[];
}

export interface ProfileSummaryDto {
  id: string;
  name: string;
  revision: number;
  path: string;
  lifecycle_stage: string;
  is_valid: boolean;
  placeholder_count: number;
  is_active: boolean;
}

export interface ProfileDocumentDto {
  path: string;
  profile: MachineProfileDto;
  validation: ProfileValidationDto;
  toml_preview: string;
}

export interface JobSetupOverrideDto {
  required_homing_axes?: AxisName[] | null;
  required_z_surface?: ZSurface | null;
  required_z_method?: ZMethod | null;
  require_dust_extraction_ready?: boolean | null;
}

export interface JobSetupRequirementsDto {
  required_homing_axes: AxisName[];
  require_xy_origin: boolean;
  required_z_surface: ZSurface;
  required_z_method: ZMethod;
  require_tool_and_fixture_check: boolean;
  require_dust_extraction_ready: boolean;
}

export type SetupCheckStatusDto =
  | 'NotRequired'
  | 'Satisfied'
  | { Pending: { reason: string } }
  | { Blocked: { reason: string } };

export interface JobSetupStateDto {
  profile_id: string | null;
  profile_revision: number | null;
  homing: SetupCheckStatusDto;
  xy_origin: SetupCheckStatusDto;
  z_reference: SetupCheckStatusDto;
  tool_and_fixture: SetupCheckStatusDto;
  accessory_interlocks: SetupCheckStatusDto;
  blocking_reasons: string[];
}

export function confirmed<T>(value: T): MeasuredValueDto<T> {
  return { status: 'confirmed', value };
}

export function placeholder<T>(value: T, note: string): MeasuredValueDto<T> {
  return { status: 'placeholder', value, note };
}

export function lifecycleLabelFr(stage: string): string {
  switch (stage) {
    case 'draft':
      return 'Brouillon';
    case 'configured':
      return 'Configuré';
    case 'software_validated':
      return 'Validé logiciel';
    case 'physically_validated':
      return 'Validé physique';
    default:
      return stage;
  }
}

export function createStarterProfile(id = 'nouvelle-shopbot', name = 'ShopBot PRS — Nouveau profil'): MachineProfileDto {
  return {
    format_version: 1,
    id,
    name,
    revision: 1,
    lifecycle: { stage: 'draft' },
    capabilities: {
      controller_family: 'shopbot-v2xx-fw222-cp210x',
      envelope_mm: {
        x_max_mm: confirmed(600),
        y_max_mm: confirmed(1200),
        z_travel_mm: confirmed(152.4),
      },
      motion_limits: {
        max_cut_feed_xy: placeholder(6000, 'Plafond maximal de coupe XY à confirmer en atelier'),
        max_cut_feed_z: placeholder(1800, 'Plafond maximal de plongée Z à confirmer en atelier'),
        max_jog_xy: confirmed(9144),
        max_jog_z: confirmed(4572),
      },
      spindle: {
        kind: 'vfd',
        min_rpm: placeholder(6000, 'Régime minimal sûr variateur à vérifier'),
        max_rpm: confirmed(18000),
        warmup_seconds: 2,
        speed_controlled_by_software: true,
        start_output_pin: confirmed(1),
      },
    },
    workshop: {
      homing: {
        x_has_switch: true,
        y_has_switch: true,
        z_has_switch: false,
        x_input_pin: confirmed(2),
        y_input_pin: confirmed(3),
        z_input_pin: null,
      },
      z_plate: {
        enabled: true,
        thickness_mm: confirmed(3.2),
        input_pin: confirmed(1),
        approach_feed_mm_min: placeholder(300, 'Vitesse d’approche palpage Z à confirmer'),
      },
      dust_extraction: {
        wired: true,
        mode: 'output_relay',
        output_pin: placeholder(5, 'Sortie libre OUT5–OUT12 à confirmer lors du câblage de l’aspiration'),
        input_pin: null,
        spinup_delay_seconds: 3,
      },
      park_position_mm: { x: 300, y: 1100, z: 120 },
      tool_change_position_mm: { x: 300, y: 80, z: 120 },
      fixed_stops: [],
    },
    workflow: {
      guided_setup_by_default: true,
      require_xy_homing: true,
      default_xy_origin: { kind: 'stock_front_left' },
      default_z_surface: 'spoilboard',
      default_z_method: 'motorized_z_plate',
      post_probe_retract: 'safe_z',
      pre_job_actions: [
        { action: 'verify_homing_xy' },
        { action: 'verify_xy_origin' },
        { action: 'establish_z_reference', method: 'motorized_z_plate' },
        { action: 'confirm_tool_and_fixtures' },
        { action: 'start_dust_extraction' },
      ],
      tool_change_actions: [
        { action: 'stop_spindle_vfd' },
        { action: 'safe_retract_z' },
        { action: 'move_to_tool_change_position' },
        { action: 'operator_confirmation', prompt: 'Changer la fraise, serrer la pince et poser la platine Z (3,2 mm)' },
        { action: 'establish_z_reference', method: 'motorized_z_plate' },
        { action: 'confirm_tool_and_fixtures' },
      ],
      post_job_actions: [
        { action: 'stop_spindle_vfd' },
        { action: 'safe_retract_z' },
        { action: 'move_to_park' },
        { action: 'stop_dust_extraction' },
      ],
    },
  };
}

/** Validation locale légère miroir de `fabsbp-profile` pour le mode maquette navigateur hors Tauri. */
export function validateProfileOfflineFallback(p: MachineProfileDto): ProfileValidationDto {
  const errors: ProfileDiagnosticDto[] = [];
  const placeholder_fields: string[] = [];

  const checkPos = (mv: MeasuredValueDto<number>, field: string) => {
    if (mv.status === 'placeholder') placeholder_fields.push(field);
    if (!Number.isFinite(mv.value) || mv.value <= 0) {
      errors.push({
        code: 'PROF-003',
        field,
        message: `la valeur (${mv.value}) doit être finie et strictement positive`,
      });
    }
  };

  if (!p.id.trim() || !p.name.trim()) {
    errors.push({ code: 'PROF-002', field: 'id/name', message: 'identifiant et nom du profil obligatoires' });
  }
  checkPos(p.capabilities.envelope_mm.x_max_mm, 'capabilities.envelope_mm.x_max_mm');
  checkPos(p.capabilities.envelope_mm.y_max_mm, 'capabilities.envelope_mm.y_max_mm');
  checkPos(p.capabilities.envelope_mm.z_travel_mm, 'capabilities.envelope_mm.z_travel_mm');
  checkPos(p.capabilities.motion_limits.max_cut_feed_xy, 'capabilities.motion_limits.max_cut_feed_xy');
  checkPos(p.capabilities.motion_limits.max_cut_feed_z, 'capabilities.motion_limits.max_cut_feed_z');
  checkPos(p.capabilities.motion_limits.max_jog_xy, 'capabilities.motion_limits.max_jog_xy');
  checkPos(p.capabilities.motion_limits.max_jog_z, 'capabilities.motion_limits.max_jog_z');

  if (p.capabilities.spindle.min_rpm.status === 'placeholder') {
    placeholder_fields.push('capabilities.spindle.min_rpm');
  }
  if (p.capabilities.spindle.max_rpm.status === 'placeholder') {
    placeholder_fields.push('capabilities.spindle.max_rpm');
  }
  if (
    p.capabilities.spindle.min_rpm.value <= 0 ||
    p.capabilities.spindle.min_rpm.value > p.capabilities.spindle.max_rpm.value
  ) {
    errors.push({
      code: 'PROF-004',
      field: 'capabilities.spindle',
      message: 'la plage de vitesse broche (min_rpm..=max_rpm) est invalide',
    });
  }

  if (p.workflow.require_xy_homing && (!p.workshop.homing.x_has_switch || !p.workshop.homing.y_has_switch)) {
    errors.push({
      code: 'PROF-005',
      field: 'workflow.require_xy_homing',
      message: 'le référencement XY est exigé mais au moins un axe X ou Y est déclaré sans capteur',
    });
  }

  if (p.workshop.z_plate?.enabled) {
    checkPos(p.workshop.z_plate.thickness_mm, 'workshop.z_plate.thickness_mm');
    if (p.workshop.z_plate.input_pin.status === 'placeholder') {
      placeholder_fields.push('workshop.z_plate.input_pin');
    }
    checkPos(p.workshop.z_plate.approach_feed_mm_min, 'workshop.z_plate.approach_feed_mm_min');
  } else if (p.workflow.default_z_method === 'motorized_z_plate') {
    errors.push({
      code: 'PROF-006',
      field: 'workflow.default_z_method',
      message: 'le palpage Z motorisé est demandé alors que la platine Z est absente ou désactivée',
    });
  }

  const allActions = [
    ...p.workflow.pre_job_actions,
    ...p.workflow.tool_change_actions,
    ...p.workflow.post_job_actions,
  ];
  const usesTopZ =
    p.workflow.post_probe_retract === 'top_limit_switch' ||
    allActions.some((a) => a.action === 'retract_z_to_top_switch');
  if (usesTopZ && !p.workshop.homing.z_has_switch) {
    errors.push({
      code: 'PROF-010',
      field: 'workflow.post_probe_retract',
      message: 'la remontée jusqu’au fin de course Z haut exige un capteur Z (Capteur Z haut activé)',
    });
  }

  if (p.lifecycle.stage === 'software_validated' || p.lifecycle.stage === 'physically_validated') {
    if (placeholder_fields.length > 0) {
      errors.push({
        code: 'PROF-008',
        field: 'lifecycle',
        message: `impossible de déclarer ${lifecycleLabelFr(p.lifecycle.stage)} tant que ${placeholder_fields.length} champ(s) restent provisoires (placeholder)`,
      });
    }
    if (
      p.lifecycle.stage === 'physically_validated' &&
      (!p.lifecycle.protocol_ref.trim() || !p.lifecycle.validated_on.trim())
    ) {
      errors.push({
        code: 'PROF-009',
        field: 'lifecycle',
        message: 'Validé physique exige une référence de protocole supervisé et une date non vides',
      });
    }
  }

  return { is_valid: errors.length === 0, errors, placeholder_fields };
}

export interface WorkflowActionCatalogItem {
  id: string;
  label: string;
  authorityBadge: 'L0' | 'L5' | 'L7';
  build: () => WorkflowActionDto;
}

export const WORKFLOW_ACTION_CATALOG: WorkflowActionCatalogItem[] = [
  { id: 'verify_homing_xy', label: 'Référencement machine XY', authorityBadge: 'L0', build: () => ({ action: 'verify_homing_xy' }) },
  { id: 'verify_xy_origin', label: 'Vérifier origine travail X0 / Y0', authorityBadge: 'L0', build: () => ({ action: 'verify_xy_origin' }) },
  { id: 'establish_z_reference', label: 'Palpage Z (platine Z)', authorityBadge: 'L5', build: () => ({ action: 'establish_z_reference', method: 'motorized_z_plate' }) },
  { id: 'confirm_tool_and_fixtures', label: 'Vérifier fraise, pince & bridage', authorityBadge: 'L0', build: () => ({ action: 'confirm_tool_and_fixtures' }) },
  { id: 'operator_confirmation', label: 'Confirmation opérateur', authorityBadge: 'L0', build: () => ({ action: 'operator_confirmation', prompt: 'Vérifier la zone de coupe avant de poursuivre' }) },
  { id: 'start_dust_extraction', label: 'Allumer l’aspiration', authorityBadge: 'L7', build: () => ({ action: 'start_dust_extraction' }) },
  { id: 'stop_dust_extraction', label: 'Arrêter l’aspiration', authorityBadge: 'L7', build: () => ({ action: 'stop_dust_extraction' }) },
  { id: 'stop_spindle_vfd', label: 'Arrêter la broche VFD', authorityBadge: 'L7', build: () => ({ action: 'stop_spindle_vfd' }) },
  { id: 'safe_retract_z', label: 'Remonter Z (SafeZ)', authorityBadge: 'L5', build: () => ({ action: 'safe_retract_z' }) },
  { id: 'retract_z_to_top_switch', label: 'Remonter Z au fin de course haut', authorityBadge: 'L5', build: () => ({ action: 'retract_z_to_top_switch' }) },
  { id: 'move_to_tool_change_position', label: 'Aller en position changement d’outil', authorityBadge: 'L5', build: () => ({ action: 'move_to_tool_change_position' }) },
  { id: 'move_to_park', label: 'Déplacer en position de parcage', authorityBadge: 'L5', build: () => ({ action: 'move_to_park' }) },
];

export function describeWorkflowActionShort(action: WorkflowActionDto): { label: string; authorityBadge: 'L0' | 'L5' | 'L7' } {
  const found = WORKFLOW_ACTION_CATALOG.find((item) => item.id === action.action);
  if (action.action === 'operator_confirmation') {
    return { label: `Confirmation : ${action.prompt}`, authorityBadge: 'L0' };
  }
  return found
    ? { label: found.label, authorityBadge: found.authorityBadge }
    : { label: action.action, authorityBadge: 'L0' };
}

export function authorityShortBadge(raw: string): string {
  if (raw.includes('Level0') || raw === 'level0_offline_only') return 'L0';
  if (raw.includes('Level5') || raw === 'level5_manual_motion') return 'L5';
  if (raw.includes('Level7') || raw === 'level7_spindle_output_control') return 'L7';
  return raw.slice(0, 6);
}
