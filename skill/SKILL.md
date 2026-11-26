---
name: stratify
description: >
  Calculate verified, deterministic internal medicine risk stratification scores
  (CHA2DS2-VASc, HEART, MELD-Na, MELD 3.0) using the local `stratify` Rust CLI.
  Use whenever a clinical task requires computing or citing one of these scores
  instead of doing mental math.
---

# `stratify` — Deterministic Clinical Risk Stratification CLI

Always invoke `stratify` rather than calculating clinical scores by hand. It returns deterministic, peer-reviewed results with clamping notices, citations, and a clinical decision support disclaimer.

## Quick Discovery (Zero Context Bloat)

```bash
stratify list --json          # List supported scores, versions, and units
stratify schema <score>       # Inspect exact JSON input contract (all fields required)
stratify <score> --help       # Inspect CLI flags and enum values
```

## Token-Efficient Output Modes

- `--compact` — **Preferred default for agents**: returns high-gravity fields (`score_id`, `score`, `score_range`, `risk_tier`, `risk_estimate`, `interpretation`, `formula_version`, `disclaimer`).
- `--json` — Full payload including itemized `breakdown`, `notes` (clamping/dialysis overrides), and primary `citations` (with PMIDs). Use when the clinician needs a full audit trail.
- `--select score,risk_tier,risk_estimate` — Project specific top-level JSON fields only.
- `--input -` — Pipe a JSON object matching `stratify schema <score>` on stdin instead of passing individual flags.

## Supported Scores & Examples (Every Field Must Be Explicit)

### 1. CHA₂DS₂-VASc (Atrial Fibrillation Stroke Risk)
```bash
stratify chadsvasc \
  --age 72 --sex female \
  --chf false --hypertension true --diabetes true \
  --stroke false --vascular false \
  --compact
```

### 2. HEART Score (Chest Pain 6-Week MACE Risk)
```bash
stratify heart \
  --history moderate --ecg non-specific --age 58 \
  --risk-factors 2 --atherosclerotic-disease false --troponin mild \
  --compact
```

### 3. MELD 3.0 (Current OPTN Liver Mortality, Adults >=18) — US Units Only
```bash
stratify meld3 \
  --sex female --bilirubin 2.4 --inr 1.6 \
  --creatinine 1.8 --sodium 131 --albumin 2.8 --dialysis false \
  --json
```

### 4. MELD-Na (Legacy OPTN 2016) — US Units Only
```bash
stratify meld-na \
  --bilirubin 4.0 --inr 2.0 --creatinine 1.2 --sodium 128 --dialysis true \
  --json
```

## Mandatory Clinical & Safety Rules

1. **Hard stop on missing data — NEVER guess `0` or `false`:** Every clinical field (including booleans like `dialysis`, `atherosclerotic_disease`, and comorbidities) is strictly required. If `stratify` exits with code `2` and `"code": "missing_fields"`, ask the clinician for those exact missing fields rather than assuming `"no"` or `0`.
2. **US laboratory units only:** Convert SI units before calling (`bilirubin` in `mg/dL`, `creatinine` in `mg/dL`, `sodium` in `mEq/L`, `albumin` in `g/dL`).
3. **Include provenance in clinical output:** Always surface the score, formula version (e.g., MELD 3.0 vs. MELD-Na), any clamping/dialysis notes, and the clinical decision support disclaimer.
