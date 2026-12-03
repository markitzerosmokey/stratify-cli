# Changelog

All notable changes to `stratify` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-02

### Breaking Changes & Migration Notes
- **Zero-default clinical inputs (`missing_fields` hard stop):** Every required clinical field—including boolean comorbidities, `dialysis`, `anticoagulated`, `valvular_af`, `hcm_or_amyloidosis`, `stemi`, and `variant`—must now be supplied explicitly. Missing or `null` fields abort before calculation with exit code `2` (or MCP `isError: true`) and a structured `"code": "missing_fields"` payload listing every absent field.
- **Mandatory explicit model `variant`:** All four calculators now require an explicit variant instead of an implicit default:
  - `chadsvasc`: `chadsvasc` (0–9, requires `sex`) or `chadsva` (2024 ESC 0–8, sex-agnostic)
  - `heart`: `heart_pathway` (Mahler 2015 overrides) or `classic` (Six 2008 / Backus 2013 numeric strata)
  - `meld-na`: `meld_na` (OPTN 2016, requires `sodium`) or `meld` (original 2002 MELD)
  - `meld3`: `with_albumin` (OPTN Policy 9.1.D, requires `albumin`) or `without_albumin` (Kim 2021 sensitivity model)
- **Unit-tagged laboratory values:** Bare untagged lab numbers are rejected. Pass explicit units on CLI (`2.4mg/dL`, `41.05umol/L`, `131mEq/L`, `28g/L`) or `{ "value": <number>, "unit": "<unit>" }` in JSON/MCP payloads. Conversions to canonical US clinical units execute before plausibility validation and clamping.
- **Pre-math plausibility & population exclusions (`implausible_input`):** Out-of-population inputs (age `<12` on MELD -> PELD, `valvular_af=true` on CHA₂DS₂-VASc, `stemi=true` on HEART) and implausible lab entry errors abort before calculation.

### Added
- **Explicit clinical score variants:** Added 2024 ESC sex-agnostic `chadsva`, `classic` vs `heart_pathway` HEART Score, original 2002 `meld` vs `meld_na`, and MELD 3.0 `with_albumin` vs `without_albumin` (including adolescent `<18` registration `7.33` constant via `age_at_registration`).
- **Structured clinical confounder `flags`:** Machine-readable clinical flags surfaced on outputs without silently altering formula math (e.g., `inr_inflated_by_anticoagulation`, `hcm_or_amyloidosis_anticoagulation_override`, `elevated_troponin_overrides_low_heart_score`).
- **SI & US unit conversion layer:** Supports `mg/dL` / `umol/L` (`µmol/L`) for bilirubin and creatinine, `mEq/L` / `mmol/L` for sodium, and `g/dL` / `g/L` for albumin with conversion provenance notes.
- **High-throughput `--batch` NDJSON streaming:** Stream newline-delimited JSON records from `--input -` or `--input <PATH>` (combinable with `--compact` or `--select`), preserving 1:1 output alignment and exiting `2` if any record fails validation.
- **Property-based & benchmark verification:** Added `proptest` monotonicity/bounds/unit-parity invariants, Kim 2021 Table 4 landmark test vectors, and zero-dependency core benchmarks (`just bench`).
- **Expanded CI & release automation:** Enforced `cargo-deny`, `cargo-machete`, `cargo-insta` snapshot verification, end-to-end stdio MCP smoke tests, and automated prebuilt macOS/Linux release binaries on `v*` tags.

### Changed
- **Zero-I/O core purity:** Decoupled CLI/MCP naming and I/O from `stratify-core` with `#![deny(clippy::print_stdout, clippy::print_stderr, clippy::dbg_macro)]`.
- **Zero-allocation fast paths & release size:** Cached JSON Schemas and static MCP `tools/list` / `list_scores` responses in `OnceLock`, switched metadata/citations to `Cow<'static, str>`, added direct zero-DOM JSON-RPC and compact calculation entrypoints, and enabled LTO + symbol stripping in release builds.

## [0.1.0] - 2026-11-26

### Added
- Initial release of `stratify-core` and `stratify` CLI + read-only stdio MCP server (`stratify mcp`).
- Verified V1 internal medicine risk stratification calculators: CHA₂DS₂-VASc, HEART Score, MELD-Na, and MELD 3.0 with PubMed-verified citations.
- Agent-first CLI discovery (`list`, `schema`), `--json` / `--compact` / `--select` output modes, stdin `--input -`, typed exit codes (`0` / `2` / `1`), and `skill/SKILL.md`.
