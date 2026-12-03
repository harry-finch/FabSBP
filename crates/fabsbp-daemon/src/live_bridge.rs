//! Live `LEVEL 5 — MANUAL MOTION` bridge inside `fabsbp-daemon` (`M12.1` / `R-016`).
//!
//! Translates desktop UI manual motion, `GoToCoordinates`, and separate manual zeroing
//! (`X0`, `Y0`, `Z0`) into safe, soft-limit-checked V2xx commands while strictly blocking
//! outputs (`OUT == 0x00`), motorized homing/probing (`M12.2`), and `.sbp` auto-run (`M13`).

use crate::{DaemonError, DaemonSnapshot};
use fabsbp_core::{
    Axis, ControllerConnection, ExecutionLifecycle, HardwareAuthorityLevel, MachineState, Point3Mm,
    TrustLevel, ZEstablishmentMethod, ZReferenceSurface,
};
use fabsbp_profile::MachineProfile;
use fabsbp_protocol::live_constrained_motion::ConstrainedAxis;
use fabsbp_protocol::live_manual::{
    HomeXyConfig, LiveManualV2xxTransport, LiveV2xxManualSession, ManualMoveSegment, ProbeZConfig,
    MANUAL_MAX_SPEED_XY_MM_S, MANUAL_MAX_SPEED_Z_MM_S, MANUAL_START_SPEED_MM_S,
};
use fabsbp_protocol::stepgen::{STEPS_PER_MM_XY, STEPS_PER_MM_Z};
use fabsbp_protocol::ControllerTransport;

/// Active live manual V2xx controller state owned by `MachineDaemon` (`LEVEL 5`).
pub struct LiveManualBridge {
    session: LiveV2xxManualSession,
    work_origin_machine_mm: Point3Mm,
    machine_state: MachineState,
    pending_z_probe_surface: Option<ZReferenceSurface>,
    default_jog_speed_xy_mm_s: f64,
    default_jog_speed_z_mm_s: f64,
}

impl LiveManualBridge {
    /// Connects to the real ShopBot V2xx controller at `LEVEL 5 — MANUAL MOTION`.
    pub fn connect() -> Result<Self, DaemonError> {
        let session = LiveV2xxManualSession::connect(HardwareAuthorityLevel::Level5ManualMotion)
            .map_err(|e| DaemonError::Ipc(e.to_string()))?;
        Ok(Self {
            session,
            work_origin_machine_mm: Point3Mm::default(),
            machine_state: MachineState::default(),
            pending_z_probe_surface: None,
            default_jog_speed_xy_mm_s: 35.0,
            default_jog_speed_z_mm_s: 20.0,
        })
    }

    /// Immediately triggers a lock-free controlled deceleration stop (`0x78`).
    pub fn stop_motion(&self) {
        self.session.stop_motion();
    }

    /// Returns `true` when the real controller is currently executing a manual move.
    #[must_use]
    pub fn is_moving(&self) -> bool {
        self.session.telemetry().moving
    }

    /// Executes a bounded incremental jog on the real ShopBot V2xx (`OUT == 0x00`).
    #[allow(clippy::cast_possible_truncation)]
    pub fn manual_jog(
        &self,
        delta_mm: Point3Mm,
        speed_mm_s: Option<f64>,
        profile: &MachineProfile,
    ) -> Result<(), DaemonError> {
        if !delta_mm.x.is_finite() || !delta_mm.y.is_finite() || !delta_mm.z.is_finite() {
            return Err(DaemonError::Ipc("déplacement jog non fini".to_owned()));
        }

        let tel = self.session.telemetry();
        let target_machine = Point3Mm {
            x: tel.position_mm.x + delta_mm.x,
            y: tel.position_mm.y + delta_mm.y,
            z: tel.position_mm.z + delta_mm.z,
        };
        self.check_soft_limits(target_machine, delta_mm, profile)?;

        let delta_steps = [
            (delta_mm.x * STEPS_PER_MM_XY).round() as i32,
            (delta_mm.y * STEPS_PER_MM_XY).round() as i32,
            (delta_mm.z * STEPS_PER_MM_Z).round() as i32,
        ];
        if delta_steps == [0, 0, 0] {
            return Ok(());
        }

        let has_z = delta_steps[2] != 0;
        let profile_max_xy = (profile.capabilities.motion_limits.max_jog_xy.value() / 60.0)
            .min(MANUAL_MAX_SPEED_XY_MM_S);
        let profile_max_z = (profile.capabilities.motion_limits.max_jog_z.value() / 60.0)
            .min(MANUAL_MAX_SPEED_Z_MM_S);

        let cruise = if has_z {
            speed_mm_s
                .unwrap_or(self.default_jog_speed_z_mm_s)
                .clamp(MANUAL_START_SPEED_MM_S, profile_max_z)
        } else {
            speed_mm_s
                .unwrap_or(self.default_jog_speed_xy_mm_s)
                .clamp(MANUAL_START_SPEED_MM_S, profile_max_xy)
        };

        self.session
            .enqueue_move_segments(vec![ManualMoveSegment {
                delta_steps,
                cruise_speed_mm_s: cruise,
            }])
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    /// Single source of truth for the active work origin (`machine - work`) used identically
    /// by `overlay_snapshot` AND `go_to_work` so displayed and commanded positions never diverge.
    fn effective_work_origin(
        &self,
        tel: &fabsbp_protocol::live_manual::LiveV2xxTelemetry,
    ) -> Point3Mm {
        let origin_z = if tel.z_probe_completed && self.pending_z_probe_surface.is_some() {
            0.0
        } else {
            self.work_origin_machine_mm.z
        };
        Point3Mm {
            x: self.work_origin_machine_mm.x,
            y: self.work_origin_machine_mm.y,
            z: origin_z,
        }
    }

    /// Moves the real ShopBot to target work coordinates (`safe_z_first` supported, soft-limit checked).
    #[allow(clippy::cast_possible_truncation, clippy::similar_names)]
    pub fn go_to_work(
        &self,
        work_x_mm: f64,
        work_y_mm: f64,
        work_z_mm: f64,
        safe_z_first: bool,
        speed_mm_s: Option<f64>,
        profile: &MachineProfile,
    ) -> Result<(), DaemonError> {
        if !work_x_mm.is_finite() || !work_y_mm.is_finite() || !work_z_mm.is_finite() {
            return Err(DaemonError::Ipc("coordonnées GoTo invalides".to_owned()));
        }
        let tel = self.session.telemetry();
        let origin = self.effective_work_origin(&tel);
        let target_machine = Point3Mm {
            x: work_x_mm + origin.x,
            y: work_y_mm + origin.y,
            z: work_z_mm + origin.z,
        };
        let total_delta = Point3Mm {
            x: target_machine.x - tel.position_mm.x,
            y: target_machine.y - tel.position_mm.y,
            z: target_machine.z - tel.position_mm.z,
        };
        self.check_soft_limits(target_machine, total_delta, profile)?;

        let profile_max_xy = (profile.capabilities.motion_limits.max_jog_xy.value() / 60.0)
            .min(MANUAL_MAX_SPEED_XY_MM_S);
        let profile_max_z = (profile.capabilities.motion_limits.max_jog_z.value() / 60.0)
            .min(MANUAL_MAX_SPEED_Z_MM_S);
        let xy_speed = speed_mm_s
            .unwrap_or(self.default_jog_speed_xy_mm_s)
            .clamp(MANUAL_START_SPEED_MM_S, profile_max_xy);
        let z_speed = speed_mm_s
            .unwrap_or(self.default_jog_speed_z_mm_s)
            .clamp(MANUAL_START_SPEED_MM_S, profile_max_z);

        let target_steps = [
            (target_machine.x * STEPS_PER_MM_XY).round() as i32,
            (target_machine.y * STEPS_PER_MM_XY).round() as i32,
            (target_machine.z * STEPS_PER_MM_Z).round() as i32,
        ];
        let cur_steps = tel.axis_steps;
        let dx = target_steps[0] - cur_steps[0];
        let dy = target_steps[1] - cur_steps[1];
        let mut segments = Vec::new();

        // Only climb to SafeZ first when XY actually moves (`dx != 0 || dy != 0`);
        // a pure Z-only GoTo moves directly to the target Z height.
        if safe_z_first && (dx != 0 || dy != 0) {
            // Retract Z cleanly to max(current_z, target_z, work_z=25 mm) before XY traverse.
            let desired_safe_z = tel
                .position_mm
                .z
                .max(target_machine.z)
                .max(origin.z + 25.0)
                .min(profile.capabilities.envelope_mm.z_travel_mm.value());
            let safe_z_steps = (desired_safe_z * STEPS_PER_MM_Z).round() as i32;
            let dz_up = safe_z_steps - cur_steps[2];
            if dz_up > 0 {
                segments.push(ManualMoveSegment {
                    delta_steps: [0, 0, dz_up],
                    cruise_speed_mm_s: z_speed,
                });
            }
            segments.push(ManualMoveSegment {
                delta_steps: [dx, dy, 0],
                cruise_speed_mm_s: xy_speed,
            });
            let z_after_retract = cur_steps[2] + dz_up.max(0);
            let dz_final = target_steps[2] - z_after_retract;
            if dz_final != 0 {
                segments.push(ManualMoveSegment {
                    delta_steps: [0, 0, dz_final],
                    cruise_speed_mm_s: z_speed,
                });
            }
        } else {
            let dz = target_steps[2] - cur_steps[2];
            if dx != 0 || dy != 0 {
                segments.push(ManualMoveSegment {
                    delta_steps: [dx, dy, 0],
                    cruise_speed_mm_s: xy_speed,
                });
            }
            if dz != 0 {
                segments.push(ManualMoveSegment {
                    delta_steps: [0, 0, dz],
                    cruise_speed_mm_s: z_speed,
                });
            }
        }

        if segments.is_empty() {
            return Ok(());
        }
        self.session
            .enqueue_move_segments(segments)
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    /// Starts smooth hold-to-move continuous jogging on one axis with soft-limit step budget.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn start_continuous_jog(
        &self,
        axis: ConstrainedAxis,
        dir: i8,
        speed_mm_s: Option<f64>,
        profile: &MachineProfile,
    ) -> Result<(), DaemonError> {
        let tel = self.session.telemetry();
        let env = &profile.capabilities.envelope_mm;
        let x_max = env.x_max_mm.value();
        let y_max = env.y_max_mm.value();
        let z_max = env.z_travel_mm.value();

        let (speed, max_mm) = match axis {
            ConstrainedAxis::X => {
                let lim = (profile.capabilities.motion_limits.max_jog_xy.value() / 60.0)
                    .min(MANUAL_MAX_SPEED_XY_MM_S);
                let spd = speed_mm_s
                    .unwrap_or(self.default_jog_speed_xy_mm_s)
                    .clamp(MANUAL_START_SPEED_MM_S, lim);
                let budget_mm = if self.is_axis_homed(Axis::X) {
                    if dir > 0 {
                        (x_max - tel.position_mm.x).max(0.0)
                    } else {
                        tel.position_mm.x.max(0.0)
                    }
                } else {
                    x_max
                };
                (spd, budget_mm)
            }
            ConstrainedAxis::Y => {
                let lim = (profile.capabilities.motion_limits.max_jog_xy.value() / 60.0)
                    .min(MANUAL_MAX_SPEED_XY_MM_S);
                let spd = speed_mm_s
                    .unwrap_or(self.default_jog_speed_xy_mm_s)
                    .clamp(MANUAL_START_SPEED_MM_S, lim);
                let budget_mm = if self.is_axis_homed(Axis::Y) {
                    if dir > 0 {
                        (y_max - tel.position_mm.y).max(0.0)
                    } else {
                        tel.position_mm.y.max(0.0)
                    }
                } else {
                    y_max
                };
                (spd, budget_mm)
            }
            ConstrainedAxis::Z => {
                let lim = (profile.capabilities.motion_limits.max_jog_z.value() / 60.0)
                    .min(MANUAL_MAX_SPEED_Z_MM_S);
                let spd = speed_mm_s
                    .unwrap_or(self.default_jog_speed_z_mm_s)
                    .clamp(MANUAL_START_SPEED_MM_S, lim);
                let budget_mm = if self.machine_state.z_reference_trust == TrustLevel::Trusted {
                    if dir > 0 {
                        (z_max - (tel.position_mm.z - self.work_origin_machine_mm.z)).max(0.0)
                    } else {
                        z_max
                    }
                } else {
                    z_max
                };
                (spd, budget_mm)
            }
        };

        let max_steps = (max_mm * axis.steps_per_mm()).floor().max(0.0) as u32;
        self.session
            .start_continuous_jog(axis, dir, speed, Some(max_steps))
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    /// Sets manual work origin XY separately without altering physical position or Z0.
    pub fn set_work_origin_xy(&mut self, x_mm: f64, y_mm: f64) {
        self.work_origin_machine_mm.x = x_mm;
        self.work_origin_machine_mm.y = y_mm;
        self.machine_state.xy_work_origin_trust = TrustLevel::Trusted;
    }

    /// Starts the `M12.2` two-pass XY machine homing cycle (`IN2` X prox, `IN3` Y prox).
    pub fn start_home_xy(&mut self, profile: &MachineProfile) -> Result<(), DaemonError> {
        if !profile.workshop.homing.x_has_switch || !profile.workshop.homing.y_has_switch {
            return Err(DaemonError::Ipc(
                "référencement XY refusé : capteurs X/Y non activés dans le profil machine"
                    .to_owned(),
            ));
        }
        let cfg = HomeXyConfig {
            max_x_travel_mm: profile.capabilities.envelope_mm.x_max_mm.value() + 50.0,
            max_y_travel_mm: profile.capabilities.envelope_mm.y_max_mm.value() + 50.0,
            ..HomeXyConfig::default()
        };
        self.session
            .start_home_xy(cfg)
            .map_err(|e| DaemonError::Ipc(e.to_string()))
    }

    /// Sets manual Z0 reference OR starts the `M12.2` double-touch motorized Z-plate probe (`IN1`).
    pub fn set_z_reference(
        &mut self,
        surface: ZReferenceSurface,
        method: ZEstablishmentMethod,
        profile: &MachineProfile,
    ) -> Result<(), DaemonError> {
        match method {
            ZEstablishmentMethod::ManualShimOrPaper => {
                // Anchor hardware Z counter directly to 0 steps (`0x81`, preserving X & Y)
                // and reset `work_origin_machine_mm.z = 0.0` so Z has zero stale offset.
                self.session
                    .set_hardware_z_steps(0)
                    .map_err(|e| DaemonError::Ipc(e.to_string()))?;
                self.work_origin_machine_mm.z = 0.0;
                self.pending_z_probe_surface = None;
                self.machine_state.z_reference_surface = Some(surface);
                self.machine_state.z_reference_trust = TrustLevel::Trusted;
                self.machine_state.z_establishment_method =
                    Some(ZEstablishmentMethod::ManualShimOrPaper);
                Ok(())
            }
            ZEstablishmentMethod::MotorizedZPlate => {
                let Some(ref z_plate) = profile.workshop.z_plate else {
                    return Err(DaemonError::Ipc(
                        "palpage Z refusé : aucune platine Z configurée dans le profil machine"
                            .to_owned(),
                    ));
                };
                if !z_plate.enabled {
                    return Err(DaemonError::Ipc(
                        "palpage Z refusé : platine Z désactivée dans le profil machine".to_owned(),
                    ));
                }
                let approach_mm_s = (z_plate.approach_feed_mm_min.value() / 60.0).clamp(3.5, 8.0);
                let cfg = ProbeZConfig {
                    plate_thickness_mm: z_plate.thickness_mm.value(),
                    fast_speed_mm_s: approach_mm_s,
                    slow_speed_mm_s: 3.5,
                    max_travel_mm: profile
                        .capabilities
                        .envelope_mm
                        .z_travel_mm
                        .value()
                        .min(130.0),
                    ..ProbeZConfig::default()
                };
                // Clear any previous manual Z offset BEFORE probing so GoTo never adds a stale offset!
                self.work_origin_machine_mm.z = 0.0;
                self.pending_z_probe_surface = Some(surface);
                self.session
                    .start_probe_z(cfg)
                    .map_err(|e| DaemonError::Ipc(e.to_string()))
            }
        }
    }

    /// Confirms tool & fixture readiness on live `MachineState`.
    pub fn confirm_tool_fixture(&mut self) {
        self.machine_state.tool_confirmed = true;
        self.machine_state.fixture_confirmed = true;
    }

    /// Overlays live V2xx hardware telemetry (`ST50`) onto a `DaemonSnapshot`.
    pub fn overlay_snapshot(&self, snap: &mut DaemonSnapshot) {
        let tel = self.session.telemetry();
        snap.live_mode = true;
        snap.live_moving = tel.moving;
        snap.live_last_error.clone_from(&tel.last_error);
        snap.live_active_operation.clone_from(&tel.active_operation);
        snap.live_plate_reminder = tel.z_probe_plate_reminder;
        snap.live_homing_repeatability_mm = tel.homing_xy_repeatability_mm;
        snap.live_z_probe_repeatability_mm = tel.z_probe_repeatability_mm;
        snap.authority = HardwareAuthorityLevel::Level5ManualMotion;
        LiveManualV2xxTransport
            .transport_name()
            .clone_into(&mut snap.transport_name);
        snap.dust_active = false;

        snap.controller_state.connection = if tel.connected {
            ControllerConnection::ConnectedActive
        } else {
            ControllerConnection::Faulted
        };
        snap.controller_state.firmware_version = Some(tel.firmware_version.to_string());

        let effective_origin = self.effective_work_origin(&tel);

        // Report work coordinates (`machine - work_origin`) matching the daemon & UI convention.
        let work_pos = Point3Mm {
            x: tel.position_mm.x - effective_origin.x,
            y: tel.position_mm.y - effective_origin.y,
            z: tel.position_mm.z - effective_origin.z,
        };
        snap.controller_state.reported_position_mm = Some(work_pos);

        snap.controller_state.reported_inputs.clear();
        snap.controller_state
            .reported_inputs
            .insert(1, tel.in1_z_plate);
        snap.controller_state
            .reported_inputs
            .insert(2, tel.in2_x_prox);
        snap.controller_state
            .reported_inputs
            .insert(3, tel.in3_y_prox);
        snap.controller_state
            .reported_inputs
            .insert(4, tel.in4_stop);

        snap.controller_state.reported_outputs.clear();
        snap.controller_state
            .reported_outputs
            .insert(1, (tel.outputs_low & 0x01) != 0);
        snap.controller_state
            .reported_outputs
            .insert(4, (tel.outputs_low & 0x08) != 0);

        let mut machine_state = self.machine_state.clone();
        if tel.homing_xy_completed {
            machine_state
                .homed_axes
                .insert(Axis::X, TrustLevel::Trusted);
            machine_state
                .homed_axes
                .insert(Axis::Y, TrustLevel::Trusted);
        }
        if tel.z_probe_completed {
            if let Some(surface) = self.pending_z_probe_surface {
                machine_state.z_reference_surface = Some(surface);
                machine_state.z_reference_trust = TrustLevel::Trusted;
                machine_state.z_establishment_method = Some(ZEstablishmentMethod::MotorizedZPlate);
            }
        }
        machine_state.estop_active = Some(tel.in4_stop);
        machine_state.spindle_physically_stopped_known = (tel.outputs_low & 0x01) == 0;
        snap.machine_state = machine_state;

        snap.execution_state.lifecycle = if tel.in4_stop || !tel.connected {
            ExecutionLifecycle::Faulted
        } else {
            ExecutionLifecycle::Idle
        };

        if let Some(ref mut engine_tel) = snap.engine_telemetry {
            engine_tel.lifecycle = snap.execution_state.lifecycle;
            engine_tel.work_origin_machine_mm = effective_origin;
            engine_tel.controller_state = snap.controller_state.clone();
            engine_tel.machine_state = snap.machine_state.clone();
            engine_tel.spindle_rpm_confirmed = Some(0);
        }
    }

    fn is_axis_homed(&self, axis: Axis) -> bool {
        if matches!(axis, Axis::X | Axis::Y) && self.session.telemetry().homing_xy_completed {
            return true;
        }
        matches!(
            self.machine_state.homed_axes.get(&axis),
            Some(TrustLevel::Trusted)
        )
    }

    fn check_soft_limits(
        &self,
        target_machine: Point3Mm,
        delta: Point3Mm,
        profile: &MachineProfile,
    ) -> Result<(), DaemonError> {
        let env = &profile.capabilities.envelope_mm;
        let x_max = env.x_max_mm.value();
        let y_max = env.y_max_mm.value();
        let z_max = env.z_travel_mm.value();

        // Always block single commands exceeding total physical axis travel even before homing.
        if delta.x.abs() > x_max + 0.01 {
            return Err(DaemonError::Ipc(format!(
                "course demandée X ({:.1} mm) dépasse la course utile ({x_max:.1} mm)",
                delta.x
            )));
        }
        if delta.y.abs() > y_max + 0.01 {
            return Err(DaemonError::Ipc(format!(
                "course demandée Y ({:.1} mm) dépasse la course utile ({y_max:.1} mm)",
                delta.y
            )));
        }
        if delta.z.abs() > z_max + 0.01 {
            return Err(DaemonError::Ipc(format!(
                "course demandée Z ({:.1} mm) dépasse la course utile ({z_max:.1} mm)",
                delta.z
            )));
        }

        // Enforce strict machine envelope soft limits whenever XY axes are homed.
        if self.is_axis_homed(Axis::X)
            && (target_machine.x < -0.05 || target_machine.x > x_max + 0.05)
        {
            return Err(DaemonError::Ipc(format!(
                "butée logicielle X atteinte : cible {:.2} mm hors [0, {x_max:.1}] mm",
                target_machine.x
            )));
        }
        if self.is_axis_homed(Axis::Y)
            && (target_machine.y < -0.05 || target_machine.y > y_max + 0.05)
        {
            return Err(DaemonError::Ipc(format!(
                "butée logicielle Y atteinte : cible {:.2} mm hors [0, {y_max:.1}] mm",
                target_machine.y
            )));
        }
        // Protect spoilboard when Z0 is established on Spoilboard (never dive below Z = 0).
        let tel = self.session.telemetry();
        let z_surface = if tel.z_probe_completed {
            self.pending_z_probe_surface
                .or(self.machine_state.z_reference_surface)
        } else {
            self.machine_state.z_reference_surface
        };
        let z_trusted =
            tel.z_probe_completed || self.machine_state.z_reference_trust == TrustLevel::Trusted;
        if z_trusted && z_surface == Some(ZReferenceSurface::Spoilboard) && target_machine.z < -0.05
        {
            return Err(DaemonError::Ipc(format!(
                "butée plateau Z : cible Z={:.2} mm sous le martyr (Z0=Plateau)",
                target_machine.z
            )));
        }
        Ok(())
    }
}
