# Radarr MCP Server

[![npm](https://img.shields.io/npm/v/@orellbuehler/radarr-mcp.svg)](https://www.npmjs.com/package/@orellbuehler/radarr-mcp)
[![npm downloads](https://img.shields.io/npm/dm/@orellbuehler/radarr-mcp.svg)](https://www.npmjs.com/package/@orellbuehler/radarr-mcp)
[![CI](https://github.com/OrellBuehler/radarr-mcp/actions/workflows/ci.yml/badge.svg)](https://github.com/OrellBuehler/radarr-mcp/actions/workflows/ci.yml)
[![license: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)

A [Model Context Protocol](https://modelcontextprotocol.io/) server that gives AI agents full
access to your [Radarr](https://radarr.video/) movie library — adding and curating movies, driving
searches, and diagnosing why a download never turned into a file.

Point Claude (or any MCP client) at it and the agent can:

- **Curate the library** — look movies up on TMDB, add them with the right root folder and quality
  profile, bulk-edit monitoring, profiles and tags, and remove what you no longer want.
- **Drive searches** — run automatic searches, list what the indexers actually returned with their
  rejection reasons and custom format scores, and grab a specific release.
- **Work the queue** — see what is downloading, remove or blocklist a stuck grab, force pending
  items through, and inspect manual import candidates.
- **Explain itself** — history per movie, blocklist, health checks, logs, scheduled tasks, indexer
  and download client tests, remote path mappings, and release title parsing.

63 tools, a single native binary (also on `npx`), works with Claude Code, Claude Desktop, Cursor, and any other MCP
client.

## Example prompts

> "Add Dune Part Two in 4K to my library and search for it."

> "Nothing from my library has downloaded since Tuesday. Figure out what broke."

> "Which monitored movies are still missing a file, and are there any releases for them right now?"

> "This grab has been stuck in the queue with an import warning for two days — what happened?"

> "Tag every movie from A24 as 'arthouse' and move them to the 4K profile."

> "What's arriving on digital in the next month that I already have monitored?"

## Why Rust

An MCP client starts its own copy of the server for every session, so what one server process
costs is paid once per open session. The server was first written in TypeScript for Node.js and is
now a Rust program that builds to a single native binary. There is no JavaScript runtime to start
and no `node_modules` to install, so there is less overhead per process.

Measured on the last Node.js release and on the Rust version named in the table:

|                                    | Node.js (0.3.1) | Rust (0.4.2)     |
| ---------------------------------- | --------------- | ---------------- |
| Time to `initialize` answer        | 265 ms          | 3 ms             |
| Resident memory after `tools/list` | 73 MB           | 6 MB             |
| Installed size                     | 29 MB           | 3.2 MB, one file |

The figures come from one machine (Ryzen 7 5800X3D, Linux x64, Node 22.17) and are the median of 5
runs. Time to `initialize` answer is the time from process start to the answer to the MCP
`initialize` request. Memory is the resident set size (RSS) after a `tools/list` request. Both
versions were started directly, not through `npx`, and the Rust figures are for the code of the
version named in the table. Other hardware will give other numbers.

These savings apply when the MCP client runs the binary itself. With `npx`, the npm process and a
small Node launcher stay running next to the server for the whole session, and it takes longer to
start. For [homeassistant-mcp](https://github.com/OrellBuehler/homeassistant-mcp), a sibling package
with the same launcher, the total was about 175 MB resident (npm about 125 MB, launcher about
45 MB, server about 4 MB) and starting took 1 to 2 s. This was not measured for this package.

`npx` is the convenient option: it needs only Node 18 or newer and no Rust toolchain, and
`npx -y @orellbuehler/radarr-mcp@latest` picks up new releases. The binary from `cargo install` or
a release download is the lean one: the client runs it directly and no Node process stays behind.

## Install

The server is a single native binary. All three ways below run the same server; they differ in how
it is started and updated (see [Why Rust](#why-rust)).

### npx

Needs Node 18 or newer and no Rust toolchain. The npm package
[`@orellbuehler/radarr-mcp`](https://www.npmjs.com/package/@orellbuehler/radarr-mcp) bundles the
binaries for Linux x64 and arm64 (static musl), macOS x64 and arm64, and Windows x64 behind a small
Node launcher.

```bash
claude mcp add radarr \
  --env RADARR_URL=http://radarr.local:7878 \
  --env RADARR_API_KEY=your-api-key \
  -- npx -y @orellbuehler/radarr-mcp@latest
```

`@latest` makes npx pick up new releases; use `@orellbuehler/radarr-mcp@X.Y.Z` to stay on one
version.

### cargo install

Needs Rust 1.85 or newer. The package is not on crates.io, so install it from GitHub:

```bash
cargo install --git https://github.com/OrellBuehler/radarr-mcp
```

This builds the current `main` and puts `radarr-mcp` in `~/.cargo/bin`. Register the binary by its
absolute path, because an MCP client may not have that directory on its `PATH`:

```bash
claude mcp add radarr \
  --env RADARR_URL=http://radarr.local:7878 \
  --env RADARR_API_KEY=your-api-key \
  -- "$HOME/.cargo/bin/radarr-mcp"
```

To build a release instead of `main`, add `--tag vX.Y.Z`. To update, run the same command again,
with `--force` if cargo reports that the package is already installed. A build from git can report
version 0.0.0, because the version is only stamped at release time.

### Prebuilt binary

Download `radarr-mcp-<platform>` (`.exe` on Windows; platforms are `linux-x64`, `linux-arm64`,
`darwin-x64`, `darwin-arm64`, `win32-x64`) from the
[GitHub Releases](https://github.com/OrellBuehler/radarr-mcp/releases) page, check it against
`SHA256SUMS`, make it executable (`chmod +x`) and register its path. Like the `cargo install`
binary, it runs without Node.

```bash
sha256sum --check --ignore-missing SHA256SUMS
chmod +x radarr-mcp-linux-x64

claude mcp add radarr \
  --env RADARR_URL=http://radarr.local:7878 \
  --env RADARR_API_KEY=your-api-key \
  -- /path/to/radarr-mcp-linux-x64
```

See [Usage with Claude Code](#usage-with-claude-code) for the equivalent JSON config. For any other
MCP client, run the binary (or `npx -y @orellbuehler/radarr-mcp@latest`) with `RADARR_URL` and
`RADARR_API_KEY` set in the environment.

## Getting an API key

`RADARR_API_KEY` is Radarr's own API key: **Settings → General → Security → API Key**. It grants
full access to the instance, so treat it like a password. The server sends it only to the
configured host: redirects are refused rather than followed, so point `RADARR_URL` at the final URL
(for example `https://` if your reverse proxy redirects from `http://`).

## Configuration

| Variable         | Required | Description                                                                                                                                                                 |
| ---------------- | -------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `RADARR_URL`     | yes\*    | Base URL of your instance, e.g. `http://radarr.local:7878`. A reverse-proxy path such as `https://media.example.com/radarr` works; `/api/v3` is stripped if you include it. |
| `RADARR_SERVER`  | no       | Alias for `RADARR_URL`. Used if `RADARR_URL` is unset.                                                                                                                      |
| `RADARR_API_KEY` | yes      | Radarr API key.                                                                                                                                                             |

\* One of `RADARR_URL` or `RADARR_SERVER` is required. The server exits at startup if the URL or
the API key is missing.

## Tools

### Movies

| Tool            | Description                                                                              |
| --------------- | ---------------------------------------------------------------------------------------- |
| `list_movies`   | Compact library listing, filtered by search term, monitoring, file state, profile or tag |
| `get_movie`     | Full record for one movie                                                                |
| `lookup_movie`  | Search TMDB by term, IMDB id or TMDB id                                                  |
| `add_movie`     | Add a movie by TMDB id with root folder, profile and add options                         |
| `update_movie`  | Merge-update one movie (monitoring, profile, path, tags), optionally moving files        |
| `edit_movies`   | Bulk-edit monitoring, profile, availability, root folder and tags                        |
| `delete_movie`  | Remove one movie, optionally with its files                                              |
| `delete_movies` | Remove several movies in one call                                                        |

### Files

| Tool                            | Description                                                  |
| ------------------------------- | ------------------------------------------------------------ |
| `list_movie_files`              | Files with quality, size, languages and media info           |
| `delete_movie_files`            | Delete files from disk, leaving the movies in the library    |
| `get_rename_preview`            | Which files the naming config would rename, and to what      |
| `list_manual_import_candidates` | Files found for a manual import, with matches and rejections |

### Searching and releases

| Tool                  | Description                                                         |
| --------------------- | ------------------------------------------------------------------- |
| `search_releases`     | Interactive indexer search with rejections and custom format scores |
| `grab_release`        | Send a release to the download client                               |
| `parse_release_title` | Ask Radarr how it parses a release title                            |

### Queue

| Tool                 | Description                                                                 |
| -------------------- | --------------------------------------------------------------------------- |
| `get_queue`          | Paged queue with progress, warnings and import errors                       |
| `get_queue_status`   | Queue counters (errors, warnings, unknown items)                            |
| `remove_queue_items` | Remove items; removing from the download client and blocklisting are opt-in |
| `grab_queue_items`   | Force pending items through                                                 |

### Activity

| Tool                     | Description                                                  |
| ------------------------ | ------------------------------------------------------------ |
| `get_calendar`           | Upcoming cinema, digital and physical release dates          |
| `get_history`            | Paged global history of grabs, imports, failures and renames |
| `get_movie_history`      | Full history for one movie                                   |
| `mark_history_failed`    | Mark a grab failed, blocklist it and trigger a replacement   |
| `get_wanted`             | Missing or cutoff-unmet movies                               |
| `get_blocklist`          | Blocklisted releases with the reason                         |
| `remove_blocklist_items` | Unblock releases                                             |

### Commands

| Tool            | Description                                                                   |
| --------------- | ----------------------------------------------------------------------------- |
| `run_command`   | Queue a command from the allowlist (searches, refresh, rescan, rename, syncs) |
| `list_commands` | Queued, running and recently finished commands                                |
| `get_command`   | Status of one command                                                         |

### Settings

| Tool                                       | Description                                                             |
| ------------------------------------------ | ----------------------------------------------------------------------- |
| `list_quality_profiles`                    | Profiles with cutoff and allowed qualities                              |
| `get_quality_profile`                      | One profile in full                                                     |
| `list_root_folders`                        | Root folders with free space and accessibility                          |
| `list_tags`                                | Tags, optionally with what uses them                                    |
| `create_tag` / `update_tag` / `delete_tag` | Tag management                                                          |
| `list_custom_formats`                      | Custom formats and their specifications                                 |
| `create_custom_format`                     | Create a custom format from specifications                              |
| `set_format_scores`                        | Set custom format scores and upgrade settings on a profile              |
| `list_quality_definitions`                 | Size limits per quality                                                 |
| `list_languages`                           | Language ids                                                            |
| `get_config`                               | Read a settings section (naming, media management, …), secrets redacted |
| `get_naming_examples`                      | Example names for the current naming config                             |

### Providers

| Tool                        | Description                                                                   |
| --------------------------- | ----------------------------------------------------------------------------- |
| `list_indexers`             | Indexers with protocol, priority and settings (secrets redacted)              |
| `test_indexers`             | Test one or all indexers                                                      |
| `list_download_clients`     | Download clients (secrets redacted)                                           |
| `test_download_clients`     | Test one or all download clients                                              |
| `list_import_lists`         | Import lists with their monitor and profile settings                          |
| `test_import_lists`         | Test one or all import lists                                                  |
| `discover_movies`           | Import list suggestions plus recommended/trending/popular feeds               |
| `list_notifications`        | Notification connections and their events (secrets and webhook URLs redacted) |
| `list_remote_path_mappings` | Download client path → Radarr path mappings                                   |

### Collections and exclusions

| Tool                 | Description                                        |
| -------------------- | -------------------------------------------------- |
| `list_collections`   | TMDB collections with missing-movie counts         |
| `update_collections` | Bulk-update collection monitoring and add settings |
| `list_exclusions`    | Import list exclusions                             |
| `add_exclusion`      | Exclude a movie from import lists                  |
| `remove_exclusions`  | Remove exclusions                                  |

### System

| Tool                | Description                               |
| ------------------- | ----------------------------------------- |
| `get_system_status` | Version, branch, runtime, database, paths |
| `get_health`        | Active health warnings and errors         |
| `get_disk_space`    | Free and total space per drive            |
| `list_tasks`        | Scheduled tasks with last and next run    |
| `get_updates`       | Available Radarr updates                  |
| `get_logs`          | Paged log entries by level                |

## Scope

The server manages the library, not the host. There is deliberately no tool for restarting or
shutting down Radarr, restoring or deleting backups, deleting log files, or writing indexer,
download client and notification definitions — those stay in the Radarr UI. Provider settings are
readable and testable, and secrets are redacted from the responses: API keys, usernames, passwords,
passkeys, cookies, tokens, webhook URLs and credentials embedded in URLs (userinfo, `apikey=`/
`passkey=`-style query parameters, key-like path segments). `get_config` redacts the same way, so the
`host` section never returns Radarr's own API key or passwords. Redaction is best-effort pattern
matching — review the output before sharing a transcript.

Destructive library actions are available but never implicit: `delete_movie`, `delete_movies` and
`remove_queue_items` default their `delete_files`/`remove_from_client`/`blocklist` flags to off, and
`run_command` only accepts commands from an allowlist — a `name` passed through `params` is ignored.

Every tool carries MCP annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`) so clients
can auto-approve reads and ask before deletes.

## Usage with Claude Code

`claude mcp add` (see [Install](#install)) registers the server for you. The equivalent JSON for a
project `.mcp.json`, or under `mcpServers` in `~/.claude.json`, with `npx`:

```json
{
  "mcpServers": {
    "radarr": {
      "command": "npx",
      "args": ["-y", "@orellbuehler/radarr-mcp@latest"],
      "env": {
        "RADARR_URL": "http://radarr.local:7878",
        "RADARR_API_KEY": "your-api-key"
      }
    }
  }
}
```

With the `cargo install` binary or a download, set `command` to its absolute path and drop `args`:

```json
{
  "mcpServers": {
    "radarr": {
      "command": "/home/you/.cargo/bin/radarr-mcp",
      "env": {
        "RADARR_URL": "http://radarr.local:7878",
        "RADARR_API_KEY": "your-api-key"
      }
    }
  }
}
```

Claude Desktop uses the same shape in `claude_desktop_config.json`.

## Development

```bash
cargo build --release   # target/release/radarr-mcp
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
scripts/update-openapi.sh [tag]   # pin radarr-openapi.json to a Radarr release
scripts/check-api.sh              # check the tools against the pinned API spec
```

`target/` grows to several GB; run `cargo clean` when you are done.

`radarr-openapi.json` is the vendored Radarr v3 API schema used as the reference when adding tools. It is pinned to a release tag (`radarr-openapi.version`); CI checks the tools' requests against it and a weekly workflow opens an `api-drift` issue when Radarr releases a newer version or changes an endpoint the tools use.

## CI / Releasing

CI runs `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and
`cargo test --locked`, builds the five release targets, and checks that the npm package installs and
answers an MCP `initialize` request.

### Releasing

Run Actions > Publish > Run workflow with the version (or `gh workflow run publish.yml -f version=X.Y.Z`).
It builds all targets, publishes one npm package containing every binary via npm
[trusted publishing](https://docs.npmjs.com/trusted-publishers) (OIDC, no tokens, retried on Sigstore
flakes), creates the tag and GitHub release with the binaries and a `SHA256SUMS` file, and
smoke-tests the published package; `dry_run` stops before publishing. The version committed in
`Cargo.toml` and `package.json` is a `0.0.0` placeholder, stamped at build time by
`scripts/set-version.sh`.

## License

MIT
