---
id: A-006
type: valider
titre: "Valider le découpage des crates Cargo et ADR-0001 (isolation démon/UI)"
element: R-022
statut: fait
cree: 2026-11-29
par: agent
fait: 2026-11-29
---

Où : Cargo.toml, crates/fabsbp-* et docs/adr/ADR-0001-isolation-demon-et-ipc.md. Quoi faire : examiner la séparation des 7 crates (fabsbp-core, protocol, sbp, profile, journal, daemon, cli — aucune dépendance UI) et relire ADR-0001 (démon isolé + socket Unix/Named Pipe NDJSON, arrêt immédiat sur coupure/blur en jog). Quoi répondre : « R-022 et ADR-0001 validés » ou indiquer les ajustements souhaités.
