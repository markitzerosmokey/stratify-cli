# `stratify` — Deterministic Internal Medicine Risk Stratification CLI & MCP Server

> **Clinical Decision Support Disclaimer:** `stratify` is a clinical decision support utility only. It is not a medical device. Always verify all inputs, units, and patient-specific clinical context before acting on any score.

`stratify` is a fast, zero-bloat Rust binary that calculates verified internal medicine risk stratification scores deterministically—so physicians and AI agents (Claude Desktop, Gemini, Claude Code, and terminal harnesses) never rely on LLM mental math for clinical formulas.

## Architecture (Single-Source, Dual-Surface)

- **`crates/stratify-core`** — Pure, zero-I/O, panic-free Rust library owning all validated formulas, pre-math physiologic plausibility bounds, unit conversions, clamping/override rules, clinical confounder `flags`, JSON Schemas (`schemars`), and PubMed-verified citations.
- **`crates/stratify-cli`** — Compiles into one native binary (`stratify`) with two symmetric interfaces:
  1. **Agent-first CLI** (`list`, `schema`, score subcommands, `--json`, `--compact`, `--select`, `--batch` NDJSON streaming, stdin `--input -`, typed exit codes `0` / `2` / `1`) + `skill/SKILL.md`.
  2. **Symmetric read-only MCP server** (`stratify mcp`) over stdio JSON-RPC 2.0 with `readOnlyHint: true`.

## Supported Scores (V1)

| ID | Score | Primary Landmark Sources & Guidelines | Range |
| :--- | :--- | :--- | :---: |
| `chadsvasc` | **CHA₂DS₂-VASc / CHA₂DS₂-VA** | Lip et al. (*Chest* 2010, PMID `19762550`); Friberg et al. (*Eur Heart J* 2012, PMID `22246443`); 2023 ACC/AHA (`chadsvasc`, PMID `38033089`) & 2024 ESC (`chadsva`, PMID `39210723`) | 0–9 / 0–8 |
| `heart` | **HEART Score** | Six et al. (*Neth Heart J* 2008, PMID `18665203`); Backus et al. (*Int J Cardiol* 2013, PMID `23465250`, `classic`); Mahler et al. (*HEART Pathway* 2015, PMID `25737484`, `heart_pathway`) | 0–10 |
| `meld-na` | **MELD-Na / MELD** | OPTN Policy 9.1 (2016) & Kim et al. (*NEJM* 2008, PMID `18768945`, `meld_na`); Wiesner et al. (2003, PMID `12512033`) & Kamath et al. (2001, PMID `11172350`, `meld`) | 6–40 |
| `meld3` | **MELD 3.0** | OPTN Policy 9.1.D (2023); Kim et al. (*Gastroenterology* 2021, PMID `34481845` — `with_albumin` & `without_albumin` models) | 6–40 |

> **Unit-Tagged Labs, Pre-Clamp Conversion & Hard-Stop Safety:** Every lab measurement MUST carry an explicit unit tag (`mg/dL` or `umol/L`/`µmol/L` for bilirubin & creatinine; `mEq/L` or `mmol/L` for sodium; `g/dL` or `g/L` for albumin) and is converted internally to canonical **US clinical units** (`mg/dL`, `mEq/L`, `g/dL`) **before** plausibility validation and **before** clamping. Bare untagged numbers, missing fields (including booleans), contraindicated populations (e.g., age `<12` on MELD -> PELD, valvular AF, acute STEMI), and implausible entry errors trigger an immediate hard stop (exit code `2` / MCP `isError: true`) before any math runs. Confounders (such as warfarin inflating INR, HCM/amyloidosis in AF, or positive troponin with a low numeric HEART score) are surfaced in structured output `flags`, never silent math changes.

---

## Install

### Prebuilt Binaries (GitHub Releases)

Download the archive for your platform (`aarch64-apple-darwin`, `x86_64-apple-darwin`, or `x86_64-unknown-linux-gnu`) plus `SHA256SUMS.txt` from [GitHub Releases](https://github.com/markitzerosmokey/stratify-cli/releases), extract `stratify` onto your `PATH`, and verify:

```bash
stratify --version
```

### Build from Source

```bash
cargo install --path crates/stratify-cli --locked
stratify --version
```

## CLI Quickstart

```bash
# Discover available scores and input schemas on demand
stratify list
stratify schema meld3

# Human-readable physician output (US units, standard with-albumin variant)
stratify meld3 --variant with-albumin --age 54 --age-at-registration 54 --sex female \
  --bilirubin 2.4mg/dL --inr 1.6 --creatinine 1.8mg/dL --sodium 131mEq/L --albumin 2.8g/dL \
  --dialysis false --anticoagulated false

# Equivalent SI units (converted internally to canonical US units before clamping)
stratify meld3 --variant with-albumin --age 54 --age-at-registration 54 --sex female \
  --bilirubin 41.05umol/L --inr 1.6 --creatinine 159.12umol/L --sodium 131mmol/L --albumin 28g/L \
  --dialysis false --warfarin false

# MELD 3.0 without-albumin sensitivity variant (e.g., after exogenous IV albumin)
stratify meld3 --variant without-albumin --age 54 --age-at-registration 54 --sex female \
  --bilirubin 2.4mg/dL --inr 1.6 --creatinine 1.8mg/dL --sodium 131mEq/L \
  --dialysis false --anticoagulated false --compact

# Token-efficient compact JSON for AI agents (HEART Pathway variant)
stratify heart --variant heart-pathway --history moderate --ecg non-specific --age 58 --risk-factors 2 \
  --atherosclerotic-disease false --troponin mild --stemi false --compact

# Full JSON audit trail (breakdown, flags, clamping notes, citations, disclaimer)
stratify chadsvasc --variant chadsvasc --age 72 --sex female --chf false --hypertension true --diabetes true \
  --stroke false --vascular false --valvular-af false --hcm-or-amyloidosis false --json

# 2024 ESC sex-agnostic CHA2DS2-VA variant (0-8; --sex omitted)
stratify chadsvasc --variant chadsva --age 72 --chf false --hypertension true --diabetes true \
  --stroke false --vascular false --valvular-af false --hcm-or-amyloidosis false --compact

# Project specific fields only
stratify chadsvasc --variant chadsvasc --age 72 --sex female --chf false --hypertension true --diabetes true \
  --stroke false --vascular false --valvular-af false --hcm-or-amyloidosis false \
  --select score,risk_tier,risk_estimate,flags

# Pipe unit-tagged JSON on stdin (same schema as MCP tools)
echo '{"variant":"meld_na","age":58,"bilirubin":{"value":4.0,"unit":"mg/dL"},"inr":2.0,"creatinine":{"value":1.2,"unit":"mg/dL"},"sodium":{"value":128.0,"unit":"mEq/L"},"dialysis":true,"anticoagulated":false}' \
  | stratify meld-na --input - --compact

# Stream newline-delimited JSON (NDJSON) records in batch mode (1 JSON line per record)
stratify meld3 --input patients.ndjson --batch --compact
cat patients.ndjson | stratify meld3 --input - --batch --select score,risk_tier,flags
```

**Typed Exit Codes:**
- `0` — Success (in `--batch` mode, every record succeeded)
- `2` — Invalid/out-of-range/inapplicable clinical input, missing flag, unknown score, or malformed JSON (structured JSON error printed to `stderr` when `--json`, `--compact`, or `--select` is used; in `--batch` mode, invalid records emit their structured error inline as JSON to keep 1:1 line alignment and the process exits `2`)
- `1` — Internal or I/O error

---

## Using with Claude Desktop (MCP)

Add `stratify` to your `claude_desktop_config.json` (on macOS: `~/Library/Application Support/Claude/claude_desktop_config.json`):

```json
{
  "mcpServers": {
    "stratify": {
      "command": "/Users/YOUR_USERNAME/.cargo/bin/stratify",
      "args": ["mcp"]
    }
  }
}
```

Restart Claude Desktop. It will expose five read-only tools (`list_scores`, `calculate_chadsvasc`, `calculate_heart`, `calculate_meld_na`, `calculate_meld3`), all annotated with `readOnlyHint: true`.

You can also inspect the MCP server interactively:

```bash
npx @modelcontextprotocol/inspector stratify mcp
```

## Using with Coding Harnesses (Claude Code, Gemini CLI, Antigravity)

Copy or symlink `skill/SKILL.md` into your harness's skills directory (for example, `~/.gemini/antigravity/skills/stratify/SKILL.md` or `~/.claude/skills/stratify/SKILL.md`) so the agent discovers `stratify` with near-zero baseline context overhead.

---

## Development & Quality Gate

Run the entire local quality bar with one command:

```bash
just check       # fmt-check, clippy (-D warnings), nextest/test, cargo-deny, cargo-machete
just snapshots   # verify insta JSON snapshots
just mcp-smoke   # end-to-end stdio JSON-RPC round-trip against `stratify mcp`
just bench       # run zero-dependency core performance benchmarks
just install     # build release binary and install to ~/.cargo/bin/stratify
```
