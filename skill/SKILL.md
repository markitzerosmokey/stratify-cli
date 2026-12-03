---
name: stratify
description: >
  Calculate verified, deterministic internal medicine risk stratification scores
  (CHA2DS2-VASc, HEART, MELD-Na, MELD 3.0) using the local `stratify` Rust CLI.
  Use whenever a clinical task requires computing or citing one of these scores
  instead of doing mental math.
---

# `stratify` — Deterministic Clinical Risk Stratification CLI

Always invoke `stratify` rather than calculating clinical scores by hand. It returns deterministic, peer-reviewed results with unit conversion notices, clamping notes, clinical confounder/override `flags`, verified citations, and a clinical decision support disclaimer.

## Quick Discovery (Zero Context Bloat)

```bash
stratify list --json          # List supported scores, versions, and unit conventions
stratify schema <score>       # Inspect exact JSON input contract (all fields required)
stratify <score> --help       # Inspect CLI flags and enum values
```

## Token-Efficient Output Modes

- `--compact` — **Preferred default for agents**: returns high-gravity fields (`score_id`, `variant`, `score`, `score_range`, `risk_tier`, `risk_estimate`, `interpretation`, `flags`, `formula_version`, `disclaimer`).
- `--json` — Full payload including itemized `breakdown`, `flags`, `notes` (unit conversions, clamping/dialysis overrides, interaction notes), and primary `citations` (with verified PMIDs).
- `--select score,risk_tier,flags` — Project specific top-level JSON fields only.
- `--input -` — Pipe a JSON object matching `stratify schema <score>` on stdin instead of passing individual flags (or pass `--input <PATH>`).
- `--batch` — Stream newline-delimited JSON (NDJSON) records from `--input -` or `--input <PATH>`, emitting one JSON result (or structured inline error) per record while exiting `2` if any record fails validation. Combines cleanly with `--compact` or `--select`.

## Supported Scores & Examples (Explicit Booleans, Variants & Unit-Tagged Labs)

### 1. CHA₂DS₂-VASc / CHA₂DS₂-VA (Non-Valvular Atrial Fibrillation Stroke Risk, Adults >=18)
Supports explicit `--variant chadsvasc` (0–9, Lip 2010 / 2023 ACC/AHA; requires `--sex`) and `--variant chadsva` (0–8, 2024 ESC sex-agnostic; `--sex` optional/omitted). Refuses valvular AF (`--valvular-af true`, mitral stenosis / mechanical valve -> warfarin mandatory) and flags HCM/cardiac amyloidosis (`--hcm-or-amyloidosis true`):
```bash
# Standard CHA2DS2-VASc (0-9; requires --sex)
stratify chadsvasc \
  --variant chadsvasc --age 72 --sex female \
  --chf false --hypertension true --diabetes true \
  --stroke false --vascular false \
  --valvular-af false --hcm-or-amyloidosis false \
  --compact

# 2024 ESC CHA2DS2-VA (0-8; sex-agnostic)
stratify chadsvasc \
  --variant chadsva --age 72 \
  --chf false --hypertension true --diabetes true \
  --stroke false --vascular false \
  --valvular-af false --hcm-or-amyloidosis false \
  --compact
```

### 2. HEART Score (Non-STEMI Chest Pain 6-Week MACE Risk, Adults >=18)
Supports explicit `--variant heart-pathway` (Mahler et al. 2015 overrides) and `--variant classic` (Six 2008 / Backus 2013 numeric strata). Refuses acute STEMI (`--stemi true` -> emergent reperfusion) and flags elevated troponin or ischemic ST deviation on low (`0-3`) numeric scores:
```bash
stratify heart \
  --variant heart-pathway --history moderate --ecg non-specific --age 58 \
  --risk-factors 2 --atherosclerotic-disease false \
  --troponin mild --stemi false \
  --compact
```

### 3. MELD 3.0 (Current OPTN Liver Mortality, Ages >=12; Under 12 -> PELD)
Supports `--variant with-albumin` (OPTN Policy 9.1.D) and `--variant without-albumin` (Kim et al. 2021 sensitivity model, e.g., after recent IV albumin), adolescent `<18` registration `7.33` constant (`--age-at-registration`), dialysis `3.0` override, and `--anticoagulated` (`--warfarin`) INR inflation flag:
```bash
# US convention (standard with-albumin model)
stratify meld3 \
  --variant with-albumin --age 54 --age-at-registration 54 --sex female \
  --bilirubin 2.4mg/dL --inr 1.6 --creatinine 1.8mg/dL \
  --sodium 131mEq/L --albumin 2.8g/dL --dialysis false --anticoagulated false \
  --json

# Equivalent SI convention (converted to canonical US units BEFORE clamping)
stratify meld3 \
  --variant with-albumin --age 54 --age-at-registration 54 --sex female \
  --bilirubin 41.05umol/L --inr 1.6 --creatinine 159.12umol/L \
  --sodium 131mmol/L --albumin 28g/L --dialysis false --warfarin false \
  --json
```

### 4. MELD-Na / MELD (Legacy OPTN 2016 / Original 2002, Ages >=12; Under 12 -> PELD)
Supports explicit `--variant meld-na` (requires `--sodium`) and `--variant meld` (original 2002 MELD without sodium):
```bash
stratify meld-na \
  --variant meld-na --age 58 --bilirubin 4.0mg/dL --inr 2.0 --creatinine 1.2mg/dL \
  --sodium 128mEq/L --dialysis true --anticoagulated false \
  --json
```

## Mandatory Clinical & Safety Rules

1. **Every lab MUST carry its explicit unit tag:** Pass `2.4mg/dL` / `41.05umol/L` on CLI or `{ "value": 2.4, "unit": "mg/dL" }` in JSON/MCP. Unit conversion always executes before plausibility checks and before clamping.
2. **Hard stop on missing data — NEVER guess `0`, `false`, or `3.5`:** Every clinical field (including `dialysis`, `anticoagulated`, `valvular_af`, `hcm_or_amyloidosis`, `stemi`, `variant`, `sex` in `chadsvasc`, `sodium` in `meld_na`, and `albumin` in `with_albumin`) is strictly required. On `"code": "missing_fields"`, ask the clinician for those exact fields.
3. **Inapplicable populations & plausibility hard stop:** Out-of-population inputs (age `<12` on MELD -> PELD, `valvular_af=true`, `stemi=true`) and implausible lab entry errors abort before math with `"code": "implausible_input"`.
4. **Surface clinical `flags` & provenance:** Always inspect `flags` (e.g., `inr_inflated_by_anticoagulation`, `elevated_troponin_overrides_low_heart_score`, `hcm_or_amyloidosis_anticoagulation_override`) alongside the score, formula version, and clinical disclaimer.
