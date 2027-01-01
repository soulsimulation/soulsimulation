# The checkout: a cloud machine, a new layout, a move

## On a cloud machine or a CI runner

In a cloud environment, CI runner or any other executor, use `scripts/bootstrap.sh` as the setup step in place of
`pnpm install` and `pnpm assets:pull`. It installs locked dependencies and pulls media only when the lockfile, the `package.json` files or
the media manifest changed since its last successful run, and `--no-media` skips the pull. It needs Node and pnpm
already on the image. The Claude cloud SessionStart hook (`scripts/cloud-session-start.sh`) is a thin wrapper around it.
Do not make another provider emulate Claude environment variables to obtain a normal checkout.

Media is listed by repository path in `tools/assets/manifest.json`; see `tools/assets/README.md` and
[the CDN](../operations/cdn.md).

## Changing the layout

A world-agnostic platform can contain a Mars template or a Little Martians asset pack. It should select behavior
from declared capabilities, body definitions and content contracts, rather than a world's spelling or a character's
display name. A new compatible world should not require editing the engine.

1. Inventory imports, dynamic loading, generated assets, test coverage and deployment inputs before moving code.
2. Define package boundaries; move code and its tests together, updating CI scope and asset/release inputs.
   Separate mechanical moves from behavioral changes.
3. Generalize content and capability inputs while preserving compatible saves, replay and asset URLs. Internal
   `sim-*` identifiers and old wire/snapshot versions are not global search-and-replace targets.
4. Retire a source only after its consumers and required capabilities have migrated.

Coordinate broad path changes with active owners before editing. A source move must not cause a feature lane to
lose its implementation or invalidate proof without review. Keep the normal tier, review and release requirements.

## Moving an existing checkout

- `.worktrees/` may hold isolated issue worktrees and `.local/` private run data, operational mappings and retained records;
  git ignores both. Actual machine paths, SSH targets, credentials and private resource identifiers do not belong in shared
  docs, issues, proof or screenshots. Keep credential files opaque; let their configured tools load them.
- Pause writers and reach a safe checkpoint for active release operations. Snapshot each worktree's branch, HEAD, tracked
  diff, untracked files, evidence and jobs, with a private old-to-new path map. Preserve unfinished work and
  accepted or failed receipts. Do not clean, reset, prune or rewrite shared
  history to make a move.
- Prefer same-filesystem renames. Move the main checkout and linked worktrees, then run `git worktree repair` from the new
  main checkout with the actual worktree paths. Confirm refs, diffs and untracked files survived.
- Repair symlinks, generated dependency launchers and private mappings. Do not blindly replace historical source SHAs, public
  domains, world names or evidence hashes.
- Verify hooks remain enabled, dependencies execute, assets resolve and a local world starts. A relocation does not justify
  repeating a paid check, rebuilding unchanged assets or declaring old failures passed. Report exactly which source or
  artifact was exercised. A later fast-forward of main is a separate source update and is recorded separately.

A directory move is not a repository transfer or a production deployment, and adds no approval, spending, scheduling or
deployment authority. Do not patch provider databases or copy credentials. Check the actual launcher, GitHub, browser and
quota capabilities; a saved environment name is not qualification.

## TypeScript toolchain

`pnpm typecheck` uses native TypeScript 7 (`@typescript/native`, aliased to `typescript`). The separate
`typescript` import resolves to the official TypeScript 6 compatibility package so test loaders can continue using
`transpileModule`; its optional CLI is `tsc6`. Keep both aliases together when updating the compiler. Node declarations
stay on the Node 22 line to match the minimum supported runtime and CI; a declaration-major bump requires a runtime
migration review.
