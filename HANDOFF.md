# Handoff: phobicdotno/solidcraft (fork) — info and to-do

Written 2026-12-10 for any other chat, login or agent picking this fork up. Read this first,
then `AGENTS.md` (the hard rules) and the skill it points to for your task.
Everything marked **(unverified)** was not checked when this was written.

## 1. What this is

- Fork of `tangency-labs/solidcraft` (clean-room, pure-Rust parametric 3D CAD: sketch solver,
  feature timeline, B-rep kernel, egui UI). Owner of the fork: `phobicdotno`.
- This file lives only on the branch `handoff` of the fork. `main` is deliberately untouched so it
  can keep tracking upstream. Do not merge `handoff` into `main` or into any PR branch.
- The fork's `main` was last at upstream commit `347c8ce8` (2026-11-16). Upstream has moved on
  since; several feature branches merged newer upstream `main` on 2026-12-02. So **`main` is
  stale (unverified how far)**.
- Issues are disabled on the fork. Upstream is where issues, PRs and milestones live.

## 2. Setup for a fresh session

```bash
git clone --depth 1 https://github.com/phobicdotno/solidcraft && cd solidcraft
git fetch --depth 1 origin handoff && git show FETCH_HEAD:HANDOFF.md   # this file
git config user.name phobicdotno && git config user.email phobic.as@gmail.com
```

- Toolchain: `rust-toolchain.toml` pins Rust 1.99.1 with rustfmt, clippy and the wasm32 target;
  rustup installs it on first `cargo` call.
- Build / run: see `docs/building.md`. Headless: `cargo build --locked --release -p solidcraft-cli`.
- **Before every commit: `cargo xtask ci`** (fmt, clippy `-D warnings`, tests, icons, assets,
  layers, wasm, lists). Not run in the session that wrote this (no code changed).
- Cloud-session quirks seen here:
  - Clones are shallow (15.7k files). To push a branch: `git -c push.negotiate=true push -u origin <branch>`.
    For history, fetch a bounded depth (`git fetch --depth=1000 origin <branch>`), never a bare fetch of `main`.
  - `gh` GraphQL is blocked: use `gh api repos/...` REST calls. Cross-fork compare
    (`tangency-labs:main...phobicdotno:main`) is blocked by the proxy.
  - Access to `tangency-labs/solidcraft` (upstream) was **not** enabled, so upstream PR status
    could not be read. Attach it with `add_repo` if the session offers it, or ask the user.
- Git identity: the user wants commits as `phobicdotno <phobic.as@gmail.com>`. The environment's
  setup script is meant to set this globally; if `git config user.name` is empty, set it as above.

## 3. Hard rules that bite most often (full list: AGENTS.md)

- No `unwrap`/`expect`/`panic`/`unsafe` in non-test code. Errors are `Result`. Input is hostile.
- No GPL/LGPL/AGPL code, not even reading it (OpenCASCADE, FreeCAD, SolveSpace, CadQuery...).
- Never copy another product's code, icons or text; never drive commercial CAD.
- Model decisions use exact geometry, not meshes (`cargo xtask mesh-decisions`).
- New UI strings: `assets/locales/pending/<slug>.json`. Attribution rows: `attribution/pending/<slug>.md`.
  Never hand-edit generated files (`docs/features.md`, `THIRD-PARTY-LICENSES.txt`).
- One topic per PR, claim with a draft PR, PR title and first sentence must stand alone.
- Regression tests go in the area's existing test file, not a per-bug file.
- Integrations with other platforms need the maintainer's yes first.

## 4. State of the fork's branches (63 branches at time of writing)

Latest commit dates are from the fork, not upstream. "PR" status against upstream is **unverified**
for every line below.

### Live feature lines (worked on 2026-11-22 → 2026-12-08)

| Feature | Branches (newest first) | Last commit |
|---|---|---|
| Slice for Laser / CNC (fabrication) | `wip/vega-slice`, `pr/fab-slice9` (Norwegian bokmål texts), `pr-assets-slice` | 2026-12-08 |
| Cell Grid (cylinder, dialog, voronoi, wall) | `wip/vega-cell-grid-wall`, `feat/cell-grid-cylinder`, `feat/cell-grid-voronoi`, `feat/cell-grid-voronoi-ui`, `feat/cell-grid-dialog`, `pr-assets-voronoi`, `pr-assets-wall` | 2026-12-07 |
| Tab and Slot (+ reliefs, flush-edge fix) | `wip/vega-tab-slot`, `feat/tab-slot`, `feat/tab-slot-relief`, `fix/tab-slot-flush-edge`, `pr-assets-tabslot` | 2026-12-07 |
| Living Hinge | `wip/vega-living-hinge`, `feat/living-hinge`, `pr-assets-hinge` | 2026-12-07 |
| Measure dual units / empty-click | `wip/vega-dual-units`, `feat/measure-dual-units`, `fix/measure-empty-click` | 2026-12-05 |
| Dogbone | `feat/dogbone`, `pr-assets-dogbone-2..4` | 2026-11-27 |
| Parameters window resize | `params-resize` (open PR #1 on the fork itself), `pr-assets` | 2026-11-08 |

The `wip/vega-*` branches are the most recent and look like they were made by another agent
session or login (they are newer than the `feat/*` branches they are named after). Treat them
as the freshest state and check how they differ from the matching `feat/*` branch before editing.

### Kernel fixes
- `fix/sphere-face-area` (2026-11-26): exact face areas (#17588, #22556), touches the known-failing-tests list.
- `fix/splitface-trace-hang` (2026-11-12): warm-start tool-surface search, cap its corners.
- `ci/upstream-75c919649`: an upstream sync/CI branch (2026-11-13).

### Probably dead (old iterations; confirm with the user before deleting anything)
- Slice: `feat/fab-slice`, `fixed/fab-slice`, `fixed/fab-slice3`, `fold/fab-slice5`,
  `pr/fab-slice`, `pr/fab-slice5..8`, and about 15 `wip/fab-slice-*` fixup/recut/round branches.
- Dogbone: `fixed/dogbone`, `fixed/dogbone2`, `fixed/dogbone3`, `pr/dogbone`, and the
  `wip/dogbone-*` branches.
- Picture-only branches (`pr-assets*`) hold screenshots for PR descriptions; keep until the PRs are merged.

## 5. To-do (in suggested order)

Nothing below has been started. Tick off here (on the `handoff` branch) as you go.

- [ ] **Get upstream access** and read the open/merged PR list for `tangency-labs/solidcraft`;
      fill in a PR column in section 4 (which branch ↔ which PR, open / merged / closed).
- [ ] **Ask the user the goal.** Which feature line is the priority? The branches show five or
      six lines in parallel; do not guess.
- [ ] **Sync `main`** with upstream (fast-forward, no local commits on `main`). Needs upstream access.
- [ ] For the chosen line: diff `wip/vega-*` against its `feat/*` twin, decide which is canonical,
      merge upstream `main` into it, run `cargo xtask ci`, fix what fails.
- [ ] Finish or close `params-resize` (PR #1 on the fork) and the review note on it (#13422).
- [ ] Decide with the user which dead branches in section 4 to delete (list them, do not delete unasked).
- [ ] Before opening any upstream PR: read `skills/solidcraft-contributing/SKILL.md`, check open
      PRs for the same topic, include screenshots, fill the `Changes a default:` line if relevant.
- [ ] Update this file (and keep it short) at the end of each working session.

## 6. Useful pointers

- Roadmap (user view): `ROADMAP.md`. Where help is wanted: `CONTRIBUTING.md` ("Where help is wanted most").
- Architecture: `docs/architecture.md`, layering `docs/layers.md`.
- Skills table by task: `AGENTS.md` ("Working on X: read the skill first").
- Running the app / MCP tools: `skills/solidcraft-agent-tools/SKILL.md`.
