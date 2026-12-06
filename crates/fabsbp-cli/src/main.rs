//! Offline CLI entry point for FabSBP inspection and future supervised hardware harnesses.

mod sim;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use fabsbp_core::HardwareAuthorityLevel;
use fabsbp_daemon::MachineDaemon;
use fabsbp_profile::{parse_profile_toml, validate_profile};
use fabsbp_protocol::live_constrained_motion::{
    run_v2xx_constrained_motion, ConstrainedAxis, V2xxConstrainedMotionConfig,
};
use fabsbp_protocol::live_non_motion::{
    run_spindle_non_motion_rpm_test, run_v2xx_non_motion_test, V2xxNonMotionConfig,
};
use fabsbp_protocol::live_readonly::{
    list_shopbot_usb_devices, probe_spindle_read_only, probe_spindle_scan_registers,
    probe_v2xx_read_only, V2xxReadOnlyProbeConfig,
};
use fabsbp_protocol::pcap::replay_capture_file;
use fabsbp_protocol::spindle_modbus::{ModbusReadOutcome, CANDIDATE_VFD_MONITOR_REGISTERS};
use fabsbp_sbp::{compile_sbp, estimate_plan_timeline, format_duration_hms, TimingAssumptions};
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(
    name = "fabsbp",
    version,
    about = "FabSBP — outils hors ligne et harnais supervisé ShopBot V2xx"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Affiche l'état du socle démon hors ligne (niveau d'autorité et transport).
    Info {
        /// Sortie au format JSON structuré.
        #[arg(long)]
        json: bool,
    },
    /// Inspecte et valide un profil machine TOML hors ligne (`M7A`).
    Profile {
        #[command(subcommand)]
        action: ProfileCommand,
    },
    /// Analyse et compile un fichier OpenSBP (`.sbp`) hors ligne (`M5`).
    Sbp {
        #[command(subcommand)]
        action: SbpCommand,
    },
    /// Rejoue et vérifie une capture passive USBPcap hors ligne (`M3.2`).
    Protocol {
        #[command(subcommand)]
        action: ProtocolCommand,
    },
    /// Détection USB passive (`LEVEL 0`) et sonde réelle en lecture seule (`M4.1`, `LEVEL 2`).
    Probe {
        #[command(subcommand)]
        action: ProbeCommand,
    },
    /// Harnais CLI supervisé du moteur d'exécution sur faux matériel V2xx (`M8`, `LEVEL 0`).
    Sim {
        #[command(subcommand)]
        action: SimCommand,
    },
}

#[derive(Debug, Subcommand)]
enum SimCommand {
    /// Exécute un `.sbp` sur `FakeV2xxController` avec prévol, soft limits, pause/jog et injection de pannes.
    Run {
        /// Chemin vers le fichier `.sbp`.
        sbp: PathBuf,
        /// Chemin vers le profil machine TOML.
        #[arg(long, default_value = "profiles/shopbot-prs-atelier.toml")]
        profile: PathBuf,
        /// Origine travail X en coordonnées machine (mm).
        #[arg(long, default_value_t = 10.0)]
        work_x: f64,
        /// Origine travail Y en coordonnées machine (mm).
        #[arg(long, default_value_t = 10.0)]
        work_y: f64,
        /// Surface de référence Z simulée (`auto` reprend celle déclarée dans le `.sbp`).
        #[arg(long, value_enum, default_value_t = sim::CliZSurface::Auto)]
        z_surface: sim::CliZSurface,
        /// Surcharge d'avance coupe (%) appliquée pendant la simulation (`20..=150`).
        #[arg(long, default_value_t = 100)]
        r#override: u16,
        /// Déclenche une pause opérateur confirmée à l'indice d'événement donné.
        #[arg(long)]
        pause_at: Option<usize>,
        /// Effectue un jog manuel pendant la pause (teste le verrou de ré-entrée SafeZ -> XY -> Z).
        #[arg(long)]
        jog_during_pause: bool,
        /// Panne déterministe à injecter dans `FakeV2xxController`.
        #[arg(long, value_enum, default_value_t = sim::CliFault::None)]
        inject_fault: sim::CliFault,
        /// Indice d'événement où la panne est injectée.
        #[arg(long, default_value_t = 20)]
        fault_at: usize,
        /// Chemin optionnel pour écrire le journal NDJSON durable (`M6`) et tester la reprise.
        #[arg(long)]
        journal: Option<PathBuf>,
        /// Sortie structurée au format JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
enum ProbeCommand {
    /// Énumère passivement les interfaces USB ShopBot CP210x (`0x10C4:0x83C4`) sans les ouvrir (`LEVEL 0`).
    List {
        /// Sortie structurée au format JSON.
        #[arg(long)]
        json: bool,
    },
    /// Exécute la sonde réelle strictement en lecture seule (`0x80 40`, `0xE0`, optionnellement Modbus `FC 0x03`).
    ReadOnly {
        /// Déverrouille explicitement l'autorité `LEVEL 2 — READ-ONLY LIVE` (après contrôle atelier `TEST_PROTOCOL_M4_1.md`).
        #[arg(long)]
        live_read_only: bool,
        /// Nombre de sondages d'état `0xE0` à réaliser (ex. 20 pour tester les entrées IN1/IN5).
        #[arg(long, default_value_t = 10)]
        polls: usize,
        /// Intervalle entre deux sondages `0xE0` en millisecondes.
        #[arg(long, default_value_t = 250)]
        interval_ms: u64,
        /// Interroge aussi `SpindleControl` (Modbus RTU `FC 0x03`, reg `0x0023`) si relié au Mac.
        #[arg(long)]
        include_spindle: bool,
        /// Sortie structurée au format JSON.
        #[arg(long)]
        json: bool,
    },
    /// Scanne en lecture seule (`LEVEL 2`, `FC 0x03` uniquement) les registres de télémétrie Modbus du variateur VFD (`COM7`, phase 0 `M15`).
    SpindleScan {
        /// Déverrouille explicitement l'autorité `LEVEL 2 — READ-ONLY LIVE` (clé broche OFF, zéro écriture).
        #[arg(long)]
        live_read_only: bool,
        /// Plage hexadécimale optionnelle `START..=END` (ex. `0x0020..=0x002F`) ; sinon utilise la liste candidate VFD.
        #[arg(long)]
        range: Option<String>,
        /// Sortie structurée au format JSON.
        #[arg(long)]
        json: bool,
    },
    /// Exécute les écritures contrôlées sans mouvement ni sortie (`M10` — `LEVEL 3` : `0xF9`, `0x81` + restauration, optionnellement RPM `COM7` broche OFF).
    NonMotion {
        /// Déverrouille explicitement l'autorité `LEVEL 3 — CONTROLLED NON-MOTION WRITE` (après lecture de `TEST_PROTOCOL_M10.md`).
        #[arg(long)]
        live_non_motion: bool,
        /// Nombre de sondages `0xE0` pour le test de tenue de liaison.
        #[arg(long, default_value_t = 40)]
        soak_polls: usize,
        /// Intervalle entre sondages de tenue de liaison (ms).
        #[arg(long, default_value_t = 250)]
        interval_ms: u64,
        /// Teste aussi la consigne RPM sur `SpindleControl` (`COM7`, clé broche IMPÉRATIVEMENT sur OFF).
        #[arg(long)]
        include_spindle: bool,
        /// Consigne RPM temporaire à écrire puis restaurer sur `COM7`.
        #[arg(long, default_value_t = 10_000)]
        test_rpm: u16,
        /// Sortie structurée au format JSON.
        #[arg(long)]
        json: bool,
    },
    /// Exécute un déplacement mono-axe strictement borné (`M11` — `LEVEL 4`, max 5 mm, 3,5..10 mm/s, zéro sortie `0xF0`).
    ConstrainedMotion {
        /// Déverrouille explicitement l'autorité `LEVEL 4 — CONSTRAINED MOTION` (après lecture de `TEST_PROTOCOL_M11.md`).
        #[arg(long)]
        live_constrained_motion: bool,
        /// Axe unique à déplacer (`x`, `y` ou `z`).
        #[arg(long, value_enum)]
        axis: CliAxis,
        /// Distance signée en millimètres (`-5.0..=5.0`, ex. `1.0`, `-1.0`, `5.0`, `-5.0`).
        #[arg(long, allow_hyphen_values = true)]
        distance_mm: f64,
        /// Vitesse en mm/s (`3.5..=10.0`, défaut `5.0`).
        #[arg(long, default_value_t = 5.0)]
        speed_mm_s: f64,
        /// Injecte une décélération propre `0x78` en cours de trajet (requiert `|distance_mm| >= 4.0`).
        #[arg(long)]
        controlled_stop: bool,
        /// Confirmation opérateur explicite obligatoire pour autoriser le déplacement physique.
        #[arg(long)]
        yes: bool,
        /// Chemin optionnel de journal JSONL (ajout durable de chaque essai `M11`).
        #[arg(long)]
        log: Option<PathBuf>,
        /// Sortie structurée au format JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliAxis {
    X,
    Y,
    Z,
}

impl From<CliAxis> for ConstrainedAxis {
    fn from(axis: CliAxis) -> Self {
        match axis {
            CliAxis::X => Self::X,
            CliAxis::Y => Self::Y,
            CliAxis::Z => Self::Z,
        }
    }
}

#[derive(Debug, Subcommand)]
enum ProtocolCommand {
    /// Décode et vérifie toutes les trames V2xx (COM6) et Modbus RTU (COM7) d'une capture `.pcapng`.
    Replay {
        /// Chemin vers la capture `.pcap` ou `.pcapng`.
        path: PathBuf,
        /// Sortie structurée au format JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
enum ProfileCommand {
    /// Valide la syntaxe, les bornes et la cohérence d'un fichier `MachineProfile` TOML.
    Validate {
        /// Chemin vers le fichier `.toml` du profil machine.
        path: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
enum SbpCommand {
    /// Compile un `.sbp` en `ExecutionPlan` et affiche son résumé, ses bornes XYZ et diagnostics.
    Inspect {
        /// Chemin vers le fichier `.sbp`.
        path: PathBuf,
        /// Sortie complète du plan au format JSON.
        #[arg(long)]
        json: bool,
    },
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_writer(std::io::stderr)
        .init();
}

fn run_profile_validate(path: &PathBuf) -> ExitCode {
    let content = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("Impossible de lire {} : {err}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let profile = match parse_profile_toml(&content) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("Profil TOML invalide ({}) : {err}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let report = validate_profile(&profile);
    println!(
        "Profil      : {} ({}, rev {})",
        profile.name, profile.id, profile.revision
    );
    println!("Cycle       : {:?}", profile.lifecycle);
    println!(
        "Fins de course : X={} Y={} Z={}",
        profile.workshop.homing.x_has_switch,
        profile.workshop.homing.y_has_switch,
        profile.workshop.homing.z_has_switch
    );
    println!(
        "Champs provisoires (placeholder) : {}",
        report.placeholder_fields.len()
    );
    for field in &report.placeholder_fields {
        println!("  - [placeholder] {field}");
    }
    if report.is_valid() {
        println!("Validation  : OK");
        ExitCode::SUCCESS
    } else {
        eprintln!("Validation  : ÉCHEC ({} erreur(s))", report.errors.len());
        for diag in &report.errors {
            eprintln!("  - [{}] {} : {}", diag.code, diag.field, diag.message);
        }
        ExitCode::FAILURE
    }
}

fn run_sbp_inspect(path: &PathBuf, json: bool) -> ExitCode {
    let content = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("Impossible de lire {} : {err}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let display_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("job.sbp");

    match compile_sbp(display_name, &content) {
        Ok(plan) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&plan).expect("plan JSON serialization")
                );
                return ExitCode::SUCCESS;
            }
            println!("Fichier        : {}", plan.source_file);
            println!("Compilateur    : {}", plan.compiler_version);
            println!("SHA-256 source : {}", plan.source_sha256);
            println!("SHA-256 plan   : {}", plan.plan_sha256);
            if let Some(surface) = plan.metadata_hints.declared_z_surface {
                println!("Origine Z décl.: {surface:?}");
            }
            if let Some(safe_z) = plan.metadata_hints.declared_safe_z_mm {
                println!("Safe Z déclaré : {safe_z:.2} mm");
            }
            if let Some(thickness) = plan.metadata_hints.declared_material_thickness_mm {
                println!("Épaisseur brut : {thickness:.2} mm");
            }
            if let Some(tool) = plan.metadata_hints.declared_tool_number {
                println!("Outil déclaré  : T{tool}");
            }
            println!(
                "Événements     : {} (linéaires={}, rapides={}, arcs={}, broche={}, sorties={}, pauses={}, hooks C*={})",
                plan.summary.total_events,
                plan.summary.linear_moves,
                plan.summary.rapid_moves,
                plan.summary.arc_moves,
                plan.summary.spindle_intents,
                plan.summary.output_intents,
                plan.summary.pauses,
                plan.summary.setup_hooks,
            );
            if let Some(bounds) = plan.bounds_mm {
                println!(
                    "Bornes XYZ (mm): X=[{:.2}, {:.2}]  Y=[{:.2}, {:.2}]  Z=[{:.2}, {:.2}]",
                    bounds.min.x,
                    bounds.max.x,
                    bounds.min.y,
                    bounds.max.y,
                    bounds.min.z,
                    bounds.max.z
                );
            } else {
                println!("Bornes XYZ (mm): aucun mouvement");
            }
            let timeline = estimate_plan_timeline(&plan, TimingAssumptions::default());
            println!(
                "Durée estimée  : {} ({:.1} s — coupe {:.1} s / {:.0} mm, rapides {:.1} s / {:.0} mm, pauses {:.1} s)",
                format_duration_hms(timeline.total_planned_s),
                timeline.total_planned_s,
                timeline.total_cutting_s,
                timeline.cutting_distance_mm,
                timeline.total_rapid_s,
                timeline.rapid_distance_mm,
                timeline.total_dwell_s,
            );
            if !plan.warnings.is_empty() {
                println!("Avertissements : {}", plan.warnings.len());
                for w in &plan.warnings {
                    println!("  - [{}] ligne {} : {}", w.code, w.line, w.message);
                }
            }
            ExitCode::SUCCESS
        }
        Err(failure) => {
            eprintln!(
                "Compilation refusée pour {} ({} erreur(s)) :",
                path.display(),
                failure.errors.len()
            );
            for err in &failure.errors {
                eprintln!("  - {err}");
            }
            ExitCode::FAILURE
        }
    }
}

fn run_protocol_replay(path: &Path, json: bool) -> ExitCode {
    match replay_capture_file(path) {
        Ok(report) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).expect("replay report JSON")
                );
                return ExitCode::SUCCESS;
            }
            println!("Capture        : {}", path.display());
            println!(
                "Paquets USB    : {} ({:.1} s)",
                report.total_usb_packets, report.duration_s
            );
            println!(
                "COM6 V2xx      : {} ctrl, {} ST50, {} identités, {} blocs vérifiés, {} ACK6, {} flux pas décodés",
                report.v2xx_control_commands,
                report.v2xx_status50_frames,
                report.v2xx_identity_frames,
                report.v2xx_motion_blocks_verified,
                report.v2xx_motion_acks,
                report.v2xx_motion_runs_decoded
            );
            if let Some(id) = &report.v2xx_identity_ascii {
                println!("Identité carte : {id}");
            }
            if let Some([x, y, z]) = report.v2xx_last_xyz_steps {
                println!(
                    "Dernier XYZ    : ({x}, {y}, {z}) pas -> ({:.2}, {:.2}, {:.2}) mm",
                    f64::from(x) / 72.183_661,
                    f64::from(y) / 72.183_661,
                    f64::from(z) / 90.229_567
                );
            }
            if report.spindle_modbus_frames_verified > 0 {
                println!(
                    "COM7 Broche    : {} trames Modbus RTU vérifiées (CRC-16 OK), dernier RPM = {:?}",
                    report.spindle_modbus_frames_verified, report.spindle_last_rpm
                );
            }
            println!("Verdict rejeu  : OK (0 erreur de somme de contrôle ou d'opcode)");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("Échec du rejeu pour {} : {err}", path.display());
            ExitCode::FAILURE
        }
    }
}

fn run_probe_list(json: bool) -> ExitCode {
    match list_shopbot_usb_devices() {
        Ok(devices) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&devices).expect("usb device list JSON")
                );
                return ExitCode::SUCCESS;
            }
            println!(
                "Énumération USB passive (LEVEL 0) — périphériques ShopBot 0x10C4:0x83C4 : {}",
                devices.len()
            );
            if devices.is_empty() {
                println!("  Aucun contrôleur ShopBot V2xx ni SpindleControl branché sur ce Mac.");
            }
            for dev in &devices {
                println!(
                    "  - {:?} | serial={} | produit={} | bus={} addr={}",
                    dev.role,
                    dev.serial_number.as_deref().unwrap_or("<absent>"),
                    dev.product.as_deref().unwrap_or("<inconnu>"),
                    dev.bus_id,
                    dev.device_address
                );
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("Échec de l'énumération USB : {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_probe_read_only(
    live_read_only: bool,
    polls: usize,
    interval_ms: u64,
    include_spindle: bool,
    json: bool,
) -> ExitCode {
    let authority = if live_read_only {
        HardwareAuthorityLevel::Level2ReadOnlyLive
    } else {
        HardwareAuthorityLevel::Level0OfflineOnly
    };
    let config = V2xxReadOnlyProbeConfig {
        poll_count: polls,
        poll_interval_ms: interval_ms,
    };

    if !json && live_read_only {
        println!(
            "Sonde M4.1 (LEVEL 2 — LECTURE SEULE) : ouverture V2xx (0x80 40 + {polls}x 0xE0)..."
        );
    }

    let report = match probe_v2xx_read_only(authority, config, |sample| {
        if !json {
            let st = &sample.status;
            let mark = if sample.inputs_changed_since_prev {
                " <<< BASCULEMENT ENTRÉE"
            } else {
                ""
            };
            println!(
                "  #{:02} (+{:4} ms) | fw={} | IN_lo=0x{:02X} (IN1={} IN2={} IN3={} IN4={}) IN_hi=0x{:02X} | XYZ=({}, {}, {}) pas | OUT=0x{:02X}{mark}",
                sample.poll_index,
                sample.elapsed_ms,
                st.firmware_version,
                st.inputs_low,
                u8::from(st.in1_z_plate_high()),
                u8::from(st.in2_x_prox_triggered()),
                u8::from(st.in3_y_prox_triggered()),
                u8::from(st.in4_stop_triggered()),
                st.inputs_high,
                st.axis_steps[0],
                st.axis_steps[1],
                st.axis_steps[2],
                st.outputs_low,
            );
        }
    }) {
        Ok(r) => r,
        Err(err) => {
            eprintln!("Sonde V2xx interrompue : {err}");
            if !live_read_only {
                eprintln!(
                    "Astuce : ajoutez --live-read-only uniquement après vérification de docs/protocol/TEST_PROTOCOL_M4_1.md."
                );
            }
            return ExitCode::FAILURE;
        }
    };

    let spindle_report = if include_spindle {
        match probe_spindle_read_only(authority) {
            Ok(sp) => Some(sp),
            Err(err) => {
                eprintln!("Sonde SpindleControl (COM7) échouée : {err}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        None
    };

    if json {
        let payload = serde_json::json!({
            "v2xx": report,
            "spindle": spindle_report,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).expect("probe report JSON")
        );
        return ExitCode::SUCCESS;
    }

    print_probe_summary(&report, spindle_report.as_ref());
    ExitCode::SUCCESS
}

#[allow(clippy::too_many_lines)]
fn run_probe_non_motion(
    live_non_motion: bool,
    soak_polls: usize,
    interval_ms: u64,
    include_spindle: bool,
    test_rpm: u16,
    json: bool,
) -> ExitCode {
    let authority = if live_non_motion {
        HardwareAuthorityLevel::Level3ControlledNonMotionWrite
    } else {
        HardwareAuthorityLevel::Level2ReadOnlyLive
    };
    let config = V2xxNonMotionConfig {
        soak_polls,
        soak_interval_ms: interval_ms,
        ..V2xxNonMotionConfig::default()
    };

    if !json && live_non_motion {
        println!(
            "Essai M10 (LEVEL 3 — ÉCRITURES SANS MOUVEMENT) : 0xF9 + 0x81 (écriture/relecture/restauration) + tenue {soak_polls}x 0xE0..."
        );
    }

    let v2xx = match run_v2xx_non_motion_test(authority, config) {
        Ok(rep) => rep,
        Err(err) => {
            eprintln!("Essai M10 V2xx refusé ou interrompu : {err}");
            if !live_non_motion {
                eprintln!(
                    "Astuce : ajoutez --live-non-motion uniquement après vérification de docs/protocol/TEST_PROTOCOL_M10.md."
                );
            }
            return ExitCode::FAILURE;
        }
    };

    let spindle = if include_spindle {
        match run_spindle_non_motion_rpm_test(authority, test_rpm) {
            Ok(sp) => Some(sp),
            Err(err) => {
                eprintln!("Essai M10 SpindleControl (COM7) échoué : {err}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        None
    };

    if json {
        let payload = serde_json::json!({ "v2xx": v2xx, "spindle": spindle });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).expect("m10 report JSON")
        );
        return ExitCode::SUCCESS;
    }

    println!("--- Bilan M10 (LEVEL 3 — sans mouvement ni sortie) ---");
    println!(
        "Périphérique           : {} (bus {}, addr {})",
        v2xx.device.serial_number.as_deref().unwrap_or("<inconnu>"),
        v2xx.device.bus_id,
        v2xx.device.device_address
    );
    println!(
        "Anti-veille macOS      : {}",
        if v2xx.sleep_inhibitor_active {
            "actif (caffeinate)"
        } else {
            "inactif"
        }
    );
    println!("Identité 64 B          : {}", v2xx.identity_ascii);
    println!("Firmware == 222        : {}", v2xx.firmware_matches_222);
    println!("Config 0xF9 (192 B)    : {}", v2xx.f9_config_ok);
    println!("Compteurs initiaux     : {:?} pas", v2xx.initial_steps);
    println!(
        "Écriture 0x81          : écrit {:?} -> relu {:?} (exact={})",
        v2xx.test_steps_written, v2xx.test_steps_readback, v2xx.write_81_exact_match
    );
    println!(
        "Restauration 0x81      : relu {:?} (exact={})",
        v2xx.restored_steps_readback, v2xx.restore_81_exact_match
    );
    println!(
        "Tenue liaison 0xE0     : {} sondages | latence min/moy/max = {}.{:02}/{}.{:02}/{}.{:02} ms | stable={}",
        v2xx.soak_polls_completed,
        v2xx.soak_min_latency_us / 1000,
        (v2xx.soak_min_latency_us % 1000) / 10,
        v2xx.soak_avg_latency_us / 1000,
        (v2xx.soak_avg_latency_us % 1000) / 10,
        v2xx.soak_max_latency_us / 1000,
        (v2xx.soak_max_latency_us % 1000) / 10,
        v2xx.positions_stable_during_soak
    );
    println!("Sorties == 0x00        : {}", v2xx.outputs_remained_zero);
    if let Some(sp) = &spindle {
        println!(
            "SpindleControl (COM7)  : initial={} -> écrit={} (ACK={}) -> relu={} -> restauré={} (ACK={})",
            sp.initial_rpm,
            sp.test_rpm_written,
            sp.write_ack_ok,
            sp.test_rpm_readback,
            sp.restored_rpm_readback,
            sp.restore_ack_ok
        );
    }

    let all_ok = v2xx.firmware_matches_222
        && v2xx.f9_config_ok
        && v2xx.write_81_exact_match
        && v2xx.restore_81_exact_match
        && v2xx.outputs_remained_zero
        && v2xx.positions_stable_during_soak
        && spindle
            .as_ref()
            .is_none_or(|sp| sp.write_ack_ok && sp.restore_ack_ok);
    if all_ok {
        println!("Verdict M10            : PASS (aucun mouvement ni sortie 0xF0)");
        ExitCode::SUCCESS
    } else {
        eprintln!("Verdict M10            : ÉCHEC — vérifier les compteurs ci-dessus");
        ExitCode::FAILURE
    }
}

#[allow(clippy::struct_excessive_bools)]
struct ConstrainedMotionCliArgs<'a> {
    live_constrained_motion: bool,
    axis: CliAxis,
    distance_mm: f64,
    speed_mm_s: f64,
    controlled_stop: bool,
    yes: bool,
    log_path: Option<&'a Path>,
    json: bool,
}

fn run_probe_constrained_motion(args: &ConstrainedMotionCliArgs<'_>) -> ExitCode {
    if !args.live_constrained_motion {
        eprintln!(
            "Refus sécurité (fail-closed) : la commande `probe constrained-motion` exige `--live-constrained-motion` (autorité LEVEL 4 — CONSTRAINED MOTION)."
        );
        eprintln!("Lire docs/protocol/TEST_PROTOCOL_M11.md avant toute exécution sur la ShopBot.");
        return ExitCode::FAILURE;
    }
    if !args.yes {
        eprintln!(
            "Refus sécurité : ajoutez `--yes` après vérification visuelle (broche OFF, pas de fraise, Z dégagé, arrêt d'urgence à portée)."
        );
        return ExitCode::FAILURE;
    }

    let config = V2xxConstrainedMotionConfig {
        axis: args.axis.into(),
        distance_mm: args.distance_mm,
        speed_mm_s: args.speed_mm_s,
        controlled_stop: args.controlled_stop,
    };

    let report = match run_v2xx_constrained_motion(
        HardwareAuthorityLevel::Level4ConstrainedMotion,
        config,
    ) {
        Ok(rep) => rep,
        Err(err) => {
            eprintln!("Échec essai M11 (LEVEL 4) : {err}");
            return ExitCode::FAILURE;
        }
    };

    if let Some(path) = args.log_path {
        if let Ok(line) = serde_json::to_string(&report) {
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
                let _ = writeln!(file, "{line}");
            }
        }
    }

    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).expect("M11 JSON serialization")
        );
        return ExitCode::SUCCESS;
    }

    print_constrained_motion_report(&report)
}

fn print_constrained_motion_report(
    report: &fabsbp_protocol::live_constrained_motion::V2xxConstrainedMotionReport,
) -> ExitCode {
    println!("=== Bilan M11 (LEVEL 4 — mouvement borné mono-axe) ===");
    println!(
        "Périphérique           : {} (bus {}, addr {})",
        report
            .device
            .serial_number
            .as_deref()
            .unwrap_or("<inconnu>"),
        report.device.bus_id,
        report.device.device_address
    );
    println!(
        "Anti-veille macOS      : {}",
        if report.sleep_inhibitor_active {
            "actif (caffeinate)"
        } else {
            "inactif"
        }
    );
    println!(
        "Consigne M11           : axe {} | {:+.2} mm à {:.1} mm/s | arrêt contrôlé={}",
        report.axis.label(),
        report.requested_distance_mm,
        report.requested_speed_mm_s,
        report.controlled_stop_mode
    );
    println!(
        "Blocs 192 B envoyés    : {} (ACK6 reçus={}, Stop IN4={})",
        report.blocks_sent,
        report.acks.len(),
        report.stop_input_triggered
    );
    for (idx, ack) in report.acks.iter().enumerate() {
        println!(
            "  ACK6 #{:<2}             : free={} seq={} IN_lo=0x{:02X} IN_hi=0x{:02X} prog=0x{:02X}",
            idx + 1,
            ack.free_slots,
            ack.block_seq,
            ack.inputs_low,
            ack.inputs_high,
            ack.progress_raw
        );
    }
    println!(
        "Pas initiaux -> finaux : {:?} -> {:?}",
        report.initial_steps, report.final_steps
    );
    println!(
        "Delta pas (réel/env.)  : {:?} / {:?} (exact ±0 pas={})",
        report.actual_delta_steps, report.sent_delta_steps, report.exact_step_match
    );
    println!(
        "Delta réel (mm)        : X={:+.3}  Y={:+.3}  Z={:+.3} | durée={} ms",
        report.actual_delta_mm[0],
        report.actual_delta_mm[1],
        report.actual_delta_mm[2],
        report.duration_ms
    );
    println!(
        "Fin de flux ST50[3..5] : {:02X} {:02X} {:02X} | retour repos stationnaire={}",
        report.completion_stream_summary[0],
        report.completion_stream_summary[1],
        report.completion_stream_summary[2],
        report.idle_stationary_confirmed
    );
    println!("Sorties == 0x00        : {}", report.outputs_remained_zero);

    let pass = report.firmware_matches_222
        && report.exact_step_match
        && report.outputs_remained_zero
        && report.idle_stationary_confirmed
        && !report.stop_input_triggered
        && (!report.controlled_stop_mode || report.controlled_stop_shortened_move);
    if pass {
        println!("Verdict M11            : PASS (déplacement borné exact ±0 pas, OUT=0x00)");
        ExitCode::SUCCESS
    } else {
        eprintln!("Verdict M11            : ÉCHEC — vérifier les compteurs ci-dessus");
        ExitCode::FAILURE
    }
}

fn parse_register_range(spec: &str) -> Result<Vec<u16>, String> {
    let parse_u16 = |s: &str| -> Result<u16, String> {
        let trimmed = s.trim();
        if let Some(hex) = trimmed
            .strip_prefix("0x")
            .or_else(|| trimmed.strip_prefix("0X"))
        {
            u16::from_str_radix(hex, 16)
                .map_err(|e| format!("registre hex invalide '{trimmed}': {e}"))
        } else {
            trimmed
                .parse::<u16>()
                .map_err(|e| format!("registre invalide '{trimmed}': {e}"))
        }
    };
    let (start_s, end_s) = spec
        .split_once("..=")
        .or_else(|| spec.split_once(".."))
        .ok_or_else(|| format!("format de plage attendu START..=END (reçu '{spec}')"))?;
    let start = parse_u16(start_s)?;
    let end = parse_u16(end_s)?;
    if end < start {
        return Err(format!("plage inversée : 0x{start:04X} > 0x{end:04X}"));
    }
    if usize::from(end - start) >= 64 {
        return Err("plage limitée à 64 registres maximum par balayage lecture seule".to_owned());
    }
    Ok((start..=end).collect())
}

fn run_probe_spindle_scan(live_read_only: bool, range: Option<&str>, json: bool) -> ExitCode {
    let authority = if live_read_only {
        HardwareAuthorityLevel::Level2ReadOnlyLive
    } else {
        HardwareAuthorityLevel::Level0OfflineOnly
    };
    let registers = match range {
        Some(spec) => match parse_register_range(spec) {
            Ok(regs) => regs,
            Err(err) => {
                eprintln!("Plage invalide : {err}");
                return ExitCode::FAILURE;
            }
        },
        None => CANDIDATE_VFD_MONITOR_REGISTERS.to_vec(),
    };
    match probe_spindle_scan_registers(authority, &registers) {
        Ok(report) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).expect("spindle scan JSON")
                );
                return ExitCode::SUCCESS;
            }
            println!(
                "Balayage Modbus RTU lecture seule (LEVEL 2, FC 0x03) — {} (esclave 0x{:02X})",
                report
                    .device
                    .serial_number
                    .as_deref()
                    .unwrap_or("<inconnu>"),
                report.slave_address
            );
            for entry in &report.entries {
                match (&entry.outcome, &entry.error) {
                    (Some(ModbusReadOutcome::Value(val)), _) => {
                        println!(
                            "  reg 0x{:04X} : VALEUR = {:5} (0x{:04X})",
                            entry.register, val, val
                        );
                    }
                    (Some(ModbusReadOutcome::Exception(code)), _) => {
                        println!(
                            "  reg 0x{:04X} : exception Modbus 0x{:02X} (non supporté)",
                            entry.register, code
                        );
                    }
                    (None, Some(err)) => {
                        println!("  reg 0x{:04X} : sans réponse ({err})", entry.register);
                    }
                    (None, None) => {}
                }
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("Balayage SpindleControl interrompu : {err}");
            if !live_read_only {
                eprintln!(
                    "Astuce : ajoutez --live-read-only uniquement après vérification de docs/protocol/TEST_PROTOCOL_M15.md (Phase 0)."
                );
            }
            ExitCode::FAILURE
        }
    }
}

fn dispatch_probe_command(action: ProbeCommand) -> ExitCode {
    match action {
        ProbeCommand::List { json } => run_probe_list(json),
        ProbeCommand::ReadOnly {
            live_read_only,
            polls,
            interval_ms,
            include_spindle,
            json,
        } => run_probe_read_only(live_read_only, polls, interval_ms, include_spindle, json),
        ProbeCommand::SpindleScan {
            live_read_only,
            range,
            json,
        } => run_probe_spindle_scan(live_read_only, range.as_deref(), json),
        ProbeCommand::NonMotion {
            live_non_motion,
            soak_polls,
            interval_ms,
            include_spindle,
            test_rpm,
            json,
        } => run_probe_non_motion(
            live_non_motion,
            soak_polls,
            interval_ms,
            include_spindle,
            test_rpm,
            json,
        ),
        ProbeCommand::ConstrainedMotion {
            live_constrained_motion,
            axis,
            distance_mm,
            speed_mm_s,
            controlled_stop,
            yes,
            log,
            json,
        } => run_probe_constrained_motion(&ConstrainedMotionCliArgs {
            live_constrained_motion,
            axis,
            distance_mm,
            speed_mm_s,
            controlled_stop,
            yes,
            log_path: log.as_deref(),
            json,
        }),
    }
}

fn print_probe_summary(
    report: &fabsbp_protocol::live_readonly::V2xxReadOnlyProbeReport,
    spindle_report: Option<&fabsbp_protocol::live_readonly::SpindleReadOnlyProbeReport>,
) {
    println!("--- Bilan M4.1 (lecture seule) ---");
    println!(
        "Périphérique      : {} (bus {}, addr {})",
        report
            .device
            .serial_number
            .as_deref()
            .unwrap_or("<inconnu>"),
        report.device.bus_id,
        report.device.device_address
    );
    println!(
        "Anti-veille macOS : {}",
        if report.sleep_inhibitor_active {
            "actif (caffeinate)"
        } else {
            "inactif"
        }
    );
    println!("Identité 64 B     : {}", report.identity_ascii);
    println!("Firmware == 222   : {}", report.firmware_matches_222);
    println!("Sorties == 0x00   : {}", report.outputs_remained_zero);
    println!(
        "Positions stables : {}",
        report.positions_remained_stationary
    );
    if let Some(last) = report.samples.last() {
        let [x, y, z] = last.status.axis_steps;
        println!(
            "Position lue (mm) : X={:.2}  Y={:.2}  Z={:.2}",
            f64::from(x) / 72.183_661,
            f64::from(y) / 72.183_661,
            f64::from(z) / 90.229_567
        );
    }
    if let Some(sp) = spindle_report {
        println!(
            "SpindleControl    : {} | esclave 0x{:02X} | RPM lu (reg 0x0023) = {} tr/min",
            sp.device.serial_number.as_deref().unwrap_or("<inconnu>"),
            sp.slave_address,
            sp.reported_rpm
        );
    }
}

fn main() -> ExitCode {
    init_tracing();
    let cli = Cli::parse();

    match cli.command {
        Command::Info { json } => {
            let daemon = MachineDaemon::new_offline();
            let snapshot = daemon.snapshot();
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&snapshot).expect("snapshot serialization")
                );
            } else {
                println!("FabSBP CLI {}", env!("CARGO_PKG_VERSION"));
                println!("Autorité matérielle : {:?}", snapshot.authority);
                println!("Transport actif     : {}", snapshot.transport_name);
                println!("Protocole IPC       : v{}", snapshot.protocol_version);
                println!(
                    "Prêt à usiner       : {}",
                    snapshot.job_setup_state.is_ready()
                );
            }
            ExitCode::SUCCESS
        }
        Command::Profile {
            action: ProfileCommand::Validate { path },
        } => run_profile_validate(&path),
        Command::Sbp {
            action: SbpCommand::Inspect { path, json },
        } => run_sbp_inspect(&path, json),
        Command::Protocol {
            action: ProtocolCommand::Replay { path, json },
        } => run_protocol_replay(&path, json),
        Command::Probe { action } => dispatch_probe_command(action),
        Command::Sim {
            action:
                SimCommand::Run {
                    sbp,
                    profile,
                    work_x,
                    work_y,
                    z_surface,
                    r#override,
                    pause_at,
                    jog_during_pause,
                    inject_fault,
                    fault_at,
                    journal,
                    json,
                },
        } => sim::run_sim(&sim::SimRunOptions {
            sbp_path: sbp,
            profile_path: profile,
            work_x_mm: work_x,
            work_y_mm: work_y,
            z_surface,
            override_pct: r#override,
            pause_at_step: pause_at,
            jog_during_pause,
            inject_fault,
            fault_at_step: fault_at,
            journal_path: journal,
            json,
        }),
    }
}
