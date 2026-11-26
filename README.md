# `stratify` — Deterministic Internal Medicine Risk Stratification CLI & MCP Server

> **Clinical Decision Support Disclaimer:** `stratify` is a clinical decision support utility only. It is not a medical device. Always verify all inputs, units, and patient-specific clinical context before acting on any score.

`stratify` is a fast, zero-bloat Rust binary that calculates verified internal medicine risk stratification scores deterministically—so physicians and AI agents (Claude Desktop, Gemini, Claude Code, and terminal harnesses) never rely on LLM mental math for clinical formulas.

## Architecture (Single-Source, Dual-Surface)

- **`crates/stratify-core`** — Pure, zero-I/O, panic-free Rust library owning all validated formulas, physiologic bounds checks, clamping rules, JSON Schemas (`schemars`), and citations.
- **`crates/stratify-cli`** — Compiles into one native binary (`stratify`) with two symmetric interfaces:
  1. **Agent-first CLI** (`list`, `schema`, score subcommands, `--json`, `--compact`, `--select`, stdin `--input -`, typed exit codes `0` / `2` / `1`) + `skill/SKILL.md`.
  2. **Symmetric read-only MCP server** (`stratify mcp`) over stdio JSON-RPC 2.0 with `readOnlyHint: true`.

## Supported Scores (V1 — US Units Only)

| ID | Score | Formula / Source | Range |
| :--- | :--- | :--- | :---: |
| `chadsvasc` | **CHA₂DS₂-VASc** | Lip et al. (*Chest* 2010, PMID `19762550`) + ACC/AHA & ESC sex-specific thresholds | 0–9 |
| `heart` | **HEART Score** | Six et al. (*Neth Heart J* 2008, PMID `18566672`); Backus et al. (*Int J Cardiol* 2013, PMID `23465250`) | 0–10 |
| `meld-na` | **MELD-Na** | OPTN/UNOS 2016; Kim et al. (*NEJM* 2008, PMID `18768945`) | 6–40 |
| `meld3` | **MELD 3.0** | OPTN 2023; Kim et al. (*Gastroenterology* 2021, PMID `34481845`) | 6–40 |

> **Units & Hard-Stop Safety:** V1 uses **US laboratory units** (`bilirubin` mg/dL, `creatinine` mg/dL, `sodium` mEq/L, `albumin` g/dL). **Clinical inputs are never defaulted**—every field (including booleans like `dialysis` and comorbidities) must be explicitly provided. Missing or `null` data triggers a hard stop (exit code `2` / MCP `isError: true`) with a structured `missing_fields` payload listing every required field.

---

## Install Locally

```bash
cargo install --path crates/stratify-cli --locked
stratify --version
```

## CLI Quickstart

```bash
# Discover available scores and input schemas on demand
stratify list
stratify schema meld3

# Human-readable physician output (default)
stratify meld3 --sex female --bilirubin 2.4 --inr 1.6 --creatinine 1.8 --sodium 131 --albumin 2.8 --dialysis false

# Token-efficient compact JSON for AI agents
stratify heart --history moderate --ecg non-specific --age 58 --risk-factors 2 --atherosclerotic-disease false --troponin mild --compact

# Full JSON audit trail (breakdown, clamping notes, citations, disclaimer)
stratify chadsvasc --age 72 --sex female --chf false --hypertension true --diabetes true --stroke false --vascular false --json

# Project specific fields only
stratify chadsvasc --age 72 --sex female --chf false --hypertension true --diabetes true --stroke false --vascular false --select score,risk_tier,risk_estimate

# Pipe JSON on stdin (same schema as MCP tools)
echo '{"bilirubin_mg_dl":4.0,"inr":2.0,"creatinine_mg_dl":1.2,"sodium_meq_l":128.0,"dialysis":true}' \
  | stratify meld-na --input - --compact
```

**Typed Exit Codes:**
- `0` — Success
- `2` — Invalid/out-of-range clinical input, missing flag, unknown score, or malformed JSON (structured JSON error printed to `stderr` when `--json`, `--compact`, or `--select` is used)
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
just check       # fmt-check, clippy (-D warnings), nextest, cargo-deny, cargo-machete
just snapshots   # verify insta JSON snapshots
just mcp-smoke   # end-to-end stdio JSON-RPC round-trip against `stratify mcp`
just install     # build release binary and install to ~/.cargo/bin/stratify
```
