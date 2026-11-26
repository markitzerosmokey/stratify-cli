---
name: stratify
description: >
  Calculate verified, deterministic internal medicine risk stratification scores
  (CHA2DS2-VASc, HEART, MELD-Na, MELD 3.0) using the local `stratify` Rust CLI.
  Use whenever a clinical task requires computing or citing one of these scores
  instead of doing mental math.
---

# `stratify` — Deterministic Clinical Risk Stratification CLI

Always invoke `stratify` rather than calculating clinical scores by hand. It returns deterministic, peer-reviewed results with unit conversion notices, clamping notes, citations, and a clinical decision support disclaimer.

## Quick Discovery (Zero Context Bloat)

```bash
stratify list --json          # List supported scores, versions, and unit conventions
stratify schema <score>       # Inspect exact JSON input contract (all fields required)
stratify <score> --help       # Inspect CLI flags and enum values
```

## Token-Efficient Output Modes

- `--compact` — **Preferred default for agents**: returns high-gravity fields (`score_id`, `score`, `score_range`, `risk_tier`, `risk_estimate`, `interpretation`, `formula_version`, `disclaimer`).
- `--json` — Full payload including itemized `breakdown`, `notes` (unit conversions, clamping/dialysis overrides), and primary `citations` (with PMIDs).
- `--select score,risk_tier,risk_estimate` — Project specific top-level JSON fields only.
- `--input -` — Pipe a JSON object matching `stratify schema <score>` on stdin instead of passing individual flags.

## Supported Scores & Examples (Explicit Booleans & Unit-Tagged Labs)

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

### 3. MELD 3.0 (Current OPTN Liver Mortality, Adults >=18)
US units (canonical) or SI units (`umol/L`, `µmol/L`, `mmol/L`, `g/L`) are both accepted and converted internally to canonical US units (`mg/dL`, `mEq/L`, `g/dL`):
```bash
# US convention
stratify meld3 \
  --sex female --bilirubin 2.4mg/dL --inr 1.6 \
  --creatinine 1.8mg/dL --sodium 131mEq/L --albumin 2.8g/dL --dialysis false \
  --json

# Equivalent SI convention (converted internally to canonical US units)
stratify meld3 \
  --sex female --bilirubin 41.05umol/L --inr 1.6 \
  --creatinine 159.12umol/L --sodium 131mmol/L --albumin 28g/L --dialysis false \
  --json
```

### 4. MELD-Na (Legacy OPTN 2016)
```bash
stratify meld-na \
  --bilirubin 4.0mg/dL --inr 2.0 --creatinine 1.2mg/dL --sodium 128mEq/L --dialysis true \
  --json
```

## Mandatory Clinical & Safety Rules

1. **Every lab MUST carry its explicit unit tag:** Pass `2.4mg/dL` / `41.05umol/L` on CLI or `{ "value": 2.4, "unit": "mg/dL" }` in JSON/MCP. Bare unitless lab numbers are rejected with exit code `2` so `mg/dL` vs `µmol/L` can never slip through.
2. **Hard stop on missing data — NEVER guess `0` or `false`:** Every clinical field (including booleans like `dialysis`, `atherosclerotic_disease`, and comorbidities) is strictly required. On `"code": "missing_fields"`, ask the clinician for those exact fields.
3. **Range & plausibility hard stop:** Impossible values (negative, `NaN`, or outside physiologic bounds after canonical US conversion) abort before math with `"code": "implausible_input"`.
4. **Include provenance in clinical output:** Always surface the score, formula version, unit conversion / clamping notes, and the clinical decision support disclaimer.
