# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A STDIO MCP server, written in Rust, that exposes the Radarr v3 REST API as tools for AI agents:
library curation, indexer searches, queue triage and diagnostics. Published to npm as
`@orellbuehler/radarr-mcp` (a launcher plus prebuilt binaries, run via `npx`) and attached as
binaries to every GitHub release. See `README.md` for the tool catalog and env-var reference.

## Commands

```bash
cargo build --release   # target/release/radarr-mcp
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
scripts/update-openapi.sh [tag]  # pin radarr-openapi.json to a Radarr release (default: latest stable)
scripts/check-api.sh             # tests with request logging, then the API contract check
scripts/check-npm-package.sh     # needs binaries/<platform>-<arch>/radarr-mcp; packs, installs, runs initialize
```

Run a single test file or pattern:

```bash
cargo test --test movies
cargo test --test movies delete_movie_defaults
```

CI (`.github/workflows/ci.yml`) runs `cargo fmt --check`, `clippy -D warnings` and `cargo test`, builds
the five release targets and runs the npm package check. The same three gates run locally on every
commit via [prek](https://github.com/j178/prek) pre-commit hooks (`.pre-commit-config.yaml`); run
`prek install` once per clone to enable them.

## Disk hygiene

`target/` grows to several GB. When work in this repo is finished, run `cargo clean`, and remove any
temporary worktrees (`git worktree remove`).

## Architecture

Request flow: `main.rs` reads `Config::from_env()`, builds a `RadarrClient` and a `Ctx`, builds the
registry with `server.rs:build_registry` and serves it over stdio with `rmcp`. Every tool calls
`client.fetch(...)`, `client.json(...)` or `client.get(...)`.

- **`src/main.rs`** — entry point. Stdio transport only (single-user). Prints the config error to
  stderr and exits 1 if `RADARR_URL`/`RADARR_SERVER` or `RADARR_API_KEY` is missing.
- **`src/config.rs`** — `Config::from_env`. `normalize_base_url` adds a scheme, drops trailing
  slashes and strips a trailing `/api` or `/api/v3` while **keeping a reverse-proxy path**
  (`https://media.example.com/radarr`).
- **`src/radarr/client.rs`** — `RadarrClient`, a thin `reqwest` wrapper. Auth is the `X-Api-Key`
  header. `fetch()` returns JSON (or text; empty bodies become `{ success: true }`), `json()` is the
  body-carrying variant. Fails on non-2xx with the response body in the message. Default timeout is
  30s because interactive indexer searches are slow. Redirects are never followed so the API key
  never leaves the configured host.
- **`src/radarr/format.rs`** — shared helpers: `build_qs` (**arrays are repeated, not comma-joined**
  — Radarr expects `movieIds=1&movieIds=2`), the `summarize_*` functions plus `summarize_paged`, and
  the redaction helpers (`is_secret_name`, `redact_url`, `redact_value`, `redact_secrets`).
- **`src/registry.rs`, `src/schema.rs`** — tool registry and a small schema DSL that emits the
  JSON Schema and reproduces the validation messages of the original zod-based implementation.
- **`src/js.rs`** — JavaScript-compatible `JSON.parse`/`JSON.stringify`, number formatting and
  TypeError texts, so output stays byte-identical to the original TypeScript server.
- **`src/tools/*.rs`** — each exports a `register(&mut Registry)` function that `server.rs` calls.
  Groups: `movies`, `files`, `queue`, `releases`, `activity` (calendar/history/wanted/blocklist),
  `commands`, `settings` (profiles, tags, config sections), `providers` (indexers, download clients,
  import lists, notifications), `library` (collections, exclusions), `system`.

## API coverage and drift

- `radarr-openapi.json` is the Radarr spec of the release tag in `radarr-openapi.version`, from `Radarr/Radarr`
  (`scripts/update-openapi.sh [tag]`, default the latest stable release). CI fails if the file is not
  byte-identical to that tag's spec (`scripts/check-openapi.sh`), so never edit it by hand.
- With `RADARR_ENDPOINT_LOG` set, the test harness (`Harness::call`) logs every request a tool makes.
  `scripts/api-contract.py` matches that log against the spec and fails for a request that is not in
  the spec, a deprecated operation, a query parameter the spec does not list, a tool no test calls,
  and a spec operation that has neither a tool nor a line in `api-scope.txt`. CI runs it after the
  tests; locally run `scripts/check-api.sh`. A tool's endpoints only count when a test exercises
  them, so every request branch of a tool needs a test (`tests/api_paths.rs` holds the smoke cases).
- `api-scope.txt` accounts for every operation without a tool: `[out of scope]` and
  `[not covered yet]` (the backlog; remove a line when a tool covers it). A line is `[METHOD ]path`,
  `*` matches anything. `[spec gaps]` holds the exact problem lines that are the spec's fault. Stale
  lines fail.
- `api-drift.yml` runs weekly and on demand: it compares the pinned spec with the spec of the latest
  stable release (`scripts/api-drift.py`) and opens or updates the one `api-drift` issue when a newer
  stable release exists or an operation the tools use changed. Pre-releases are ignored.
- To move to a new release: `scripts/update-openapi.sh [tag]` (prints what changed for the
  operations the tools use), then `scripts/check-api.sh`, give every new operation a tool or a line
  in `api-scope.txt` and adapt the tools whose operations changed.

## Conventions

- **Tool shape:** `r.tool(name, description, schema, Ann::X, |ctx, args| async move { ... })`. The
  schema is built with the DSL in `schema.rs`, the annotation is one of `Ann::{Read, Write, Update,
  Destructive, DestructiveOnce}`; `tests/server.rs` fails if the annotation does not match the name
  prefix (`get|list|search|lookup|parse|test|discover` are read-only).
- **Tool arguments are snake_case, Radarr's JSON is camelCase.** Map at the boundary in the handler.
- **Summarize list responses.** Radarr returns the entire library from `/api/v3/movie` and embeds a
  full `MovieResource` in queue, history and blocklist records; never pass those through raw. Add a
  `summarize_*` helper instead, and keep `get_*` singular tools full-fidelity.
- **Bulk endpoints only for more than one id.** `remove_queue_items`, `delete_movie_files`,
  `remove_blocklist_items` and `remove_exclusions` take an id array and hit the single-item endpoint
  when there is exactly one — Radarr's `/bulk` routes take a JSON body on DELETE.
- **Don't add comments or docstrings** (per global preference).
- **Scope is the library, not the host.** No restart/shutdown, no backup restore or delete, no log
  file deletion, and no create/update/delete for indexers, download clients or notifications — those
  are read-and-test only, and `safe_fields` in `src/tools/providers.rs` redacts any field whose
  `privacy` is not `normal` or whose name matches the secret-name test, scrubs credentials out of
  URL values, and cuts notification URLs down to their origin. `get_config` runs every section
  through `redact_secrets`. `run_command` is limited to the `COMMANDS` allowlist in
  `src/tools/commands.rs`, and the allowlisted name always overrides `params`. Destructive library
  tools exist but default their `delete_files`/`remove_from_client`/`blocklist`/`addImportExclusion`
  flags to false.
- **Versions:** the committed version is the placeholder `0.0.0` in `Cargo.toml`, `Cargo.lock` and
  `package.json`; never bump it. A release stamps the real version at build time with
  `scripts/set-version.sh X.Y.Z` (`scripts/check-npm-package.sh` checks both files agree).
- **Secrets:** the repo is public. Never log the API key; only read it from env. Tests use fake
  credentials.
- `radarr-openapi.json` (pinned to a Radarr release tag, `scripts/update-openapi.sh`) is
  the reference for what endpoints and fields exist — consult it when adding tools rather than
  guessing.

## Releasing

Actions > Publish > Run workflow > version (or `gh workflow run publish.yml -f version=X.Y.Z`),
from `main`. It builds with that version, tests, publishes to npm (retried on Sigstore flakes), then
creates the tag `vX.Y.Z` and the GitHub release with the binaries. After publishing it installs the
package with `npx` on Linux, macOS and Windows and checks `initialize` and `tools/list`
(`scripts/smoke-test.mjs`). Tick `dry_run` to build, test, `npm publish --dry-run` and smoke-test the
packed tarball without publishing. Drafting a release in the GitHub UI also publishes (version = tag
without the `v`). Dependabot patch and minor PRs merge themselves once CI passes
(`dependabot-automerge.yml`).

## Tests

Integration tests live in `tests/*.rs`, one file per tool group plus `client.rs` and `server.rs`.
`tests/common/mod.rs` starts a `wiremock` server, builds the full registry against it, and exposes
`call`, scripted replies and the recorded requests, so tests assert the exact request URL, method and
body plus the output shaping. `config` and `format` tests are unit tests inside `src/`.
