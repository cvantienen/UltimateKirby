# Maintaining documentation

## Keep one owner per topic

- [Architecture](ARCHITECTURE.md): live flow and shared-state boundaries.
- [Code map](ARCHITECTURE.md#source-map): physical files versus public Rust paths.
- [Development](DEVELOPMENT.md) and core `docs/DEVELOPER_GUIDE.md`: change workflow
  and compact Rust/API essentials, not duplicate feature manuals.
- [Timing](OBSERVATIONS_AND_TIMING.md), [ownership](ACTION_OWNERSHIP.md) and
  [safety](RUNTIME_SAFETY.md): their respective contracts.
- Feature/settings/sequence guides: exact controls, accepted fields and behavior.
- This page: documentation workflow and unverified follow-up, not release promises.

Prefer short links to repeated walkthroughs. Preserve linked anchors or small
landing pages when consolidating. Do not delete pages merely because tests or
navigation still reference them; audit those references before an authorized
removal. Consolidation removes replaced pages only after migrating incoming links.

## Site workflow (reference commands)

```sh
python3 -m venv .venv-docs
.venv-docs/bin/python -m pip install -r requirements-docs.txt
.venv-docs/bin/python -m mkdocs serve
.venv-docs/bin/python -m mkdocs build --strict
```

Run setup only when needed/authorized. Source pages live in `docs/`; `mkdocs.yml`
owns navigation. Use relative Markdown links for pages and inline repository paths
for Rust/configuration outside the published tree. Generated `site/` is not source.
Use an existing documentation environment when available; install dependencies only
when the chosen check reports they are missing.

## Generated references

Fighter pages under `docs/fighters/` are linked from [Fighters](FIGHTERS.md).
Their generator reads Rust, deployment text and canonical data; do not run it
without permission for all inputs or hand-edit generated markers. Authored notes
belong outside those markers. Standalone HTML cheat sheets are generated from
maintained Markdown, not separately authored references.

```sh
python3 tools/maintenance/update_fighter_docs.py --check
.venv-docs/bin/python tools/maintenance/update_cheatsheets.py --check
```

Use generation mode only for an authorized refresh. Static generators/site checks
verify their presentation/reference contracts, not native behavior.

## Evidence and releases

Distinguish Rust fallbacks, supplied catalog settings, fighter overrides and
installed device state. Do not carry historical test counts or failures as a fresh
baseline. Existing host/build success is not device compatibility, timing,
performance or perfect refactor parity.

Version changes, Cargo descriptions, release artifacts, plugin builds and uploads
are separate tasks; follow [Build](BUILD.md) only when requested. Preserve
unrelated/uncommitted work. This documentation consolidation changes none of them.

## Consolidation and actionable follow-up

The old agent/provider and backlog pages were consolidated here and into
[Development](DEVELOPMENT.md). Removed feature pages are consolidated in
[Legacy features](LEGACY_FEATURES.md).
Keep device follow-up limited to reproducible Kirby Bair/roll/grab, Yoshi,
doubles/Training integration and executable/acceptance/performance validation.
Audit source-contract checkers after file moves before relying on them. These
are unverified candidates, not confirmed bugs or release commitments.

Check telemetry and calibration claims against current code, not old fixtures.
The plugin now records bounded native observations, available queries, controller
metadata and capture losses in versioned battle logs; the workbench decodes v1–v8.
This is not exhaustive fight reconstruction or native UDP telemetry. See
[Workbench](WORKBENCH.md) for coverage, import/export and device-validation limits.
