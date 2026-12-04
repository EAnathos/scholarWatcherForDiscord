# Contributing to ScholarWatcherForDiscord

Thanks for your interest in contributing! This guide covers the local setup, the branch and commit rules, and the code conventions of the project.

## Table of contents

- [Prerequisites](#prerequisites)
- [Local setup](#local-setup)
- [Project structure](#project-structure)
- [Branches](#branches)
- [Commits](#commits)
- [Pull requests](#pull-requests)
- [Code conventions](#code-conventions)
- [Common tasks](#common-tasks)
- [Tests](#tests)
- [Deployment](#deployment)

## Prerequisites

- **Rust** (stable, edition 2024): install with [rustup](https://rustup.rs)
- **PostgreSQL**: a local instance, a Docker container, or a free [Neon](https://neon.tech) database
- **A Discord application** dedicated to development: create one on the [Discord Developer Portal](https://discord.com/developers/applications), add a bot, and invite it to a test server with the `bot` and `applications.commands` scopes
- **A SerpApi key** (optional, only to test the Google Scholar source): [serpapi.com](https://serpapi.com) has a free tier

> Never use the production bot token or database for development.

## Local setup

```bash
git clone https://github.com/EAnathos/scholarWatcherForDiscord.git
cd scholarWatcherForDiscord
git config core.hooksPath .githooks   # enable the commit hooks
cp .env.example .env                  # then fill in the values
```

Environment variables (validated at startup by `src/config.rs`; a `.env` file in the working directory is loaded automatically):

| Variable         | Description                                                                   |
| ---------------- | ----------------------------------------------------------------------------- |
| `DISCORD_TOKEN`  | Bot token of your development application                                    |
| `DISCORD_APP_ID` | Application ID of your development application                               |
| `ENCRYPTION_KEY` | 64 hex characters, encrypts SerpApi keys stored in the database (AES-256-GCM) |
| `DATABASE_URL`   | PostgreSQL connection string                                                  |
| `LOG_LEVEL`      | `debug`, `info` (default), `warn` or `error`                                  |

Generate an encryption key with `openssl rand -hex 32`.

Register the slash commands on your test server, then start the bot. Database migrations are applied automatically at startup.

```bash
cargo run -- register --guild=YOUR_TEST_GUILD_ID
cargo run
```

Registering commands on a single guild is instant; global registration (`cargo run -- register`) can take up to an hour to propagate.

### Useful commands

| Command                                     | Description                                        |
| ------------------------------------------- | -------------------------------------------------- |
| `cargo run`                                 | Run the bot                                        |
| `cargo run -- register [--guild=ID]`        | Register slash commands (globally or on one guild) |
| `cargo test`                                | Run the tests                                      |
| `cargo clippy --all-targets -- -D warnings` | Lint (CI fails on any warning)                     |
| `cargo fmt`                                 | Format the code (`rustfmt.toml`)                   |
| `cargo build --release`                     | Optimized build in `target/release/scholarwatcher` |

## Project structure

```
Discord (bot) → Watch (runs & scheduling) → Sources (APIs) → Db (PostgreSQL)
```

```
src/
├── main.rs              # Entry point: CLI (run / register), wiring, shutdown
├── config.rs            # Environment validation
├── crypto.rs            # AES-256-GCM for stored API keys
├── http.rs              # JSON GET with retries
├── i18n.rs              # Translations from locales/*.json
├── db/                  # PostgreSQL repositories (one file per table)
├── sources/             # Source trait, registry (SourceKind) and adapters
│   ├── serpapi.rs       #   Google Scholar via SerpApi
│   └── antcat.rs        #   AntCat (ant taxonomy references)
├── watch/               # Watch runs, cron parsing and per-guild scheduler
└── bot/                 # Discord layer (poise / serenity)
    ├── commands/        #   Slash commands: /help, /keywords, /watch
    ├── components.rs    #   Buttons and modals
    ├── custom_id.rs     #   Typed custom IDs of buttons and modals
    ├── embeds.rs        #   Embeds and message components
    └── events.rs        #   Gateway events (interactions, guild join/leave)
locales/                 # en.json (reference) and fr.json
migrations/              # SQL migrations (sqlx), applied at startup
tests/fixtures/          # Test data
docs/                    # GitHub Pages site (landing page, privacy, ToS)
```

User documentation (setup, commands, self-hosting, FAQ) lives in the [Wiki](https://github.com/EAnathos/scholarWatcherForDiscord/wiki).

## Branches

There is **no `develop` branch**: the project has no pre-production environment, and **`master` is production**. Every push to `master` that passes CI is automatically built and deployed to the VPS.

- **Never push directly to `master`**: always go through a pull request.
- Create short-lived branches from an up-to-date `master`:

  ```bash
  git switch master && git pull
  git switch -c feat/short-description
  ```

- Branch names follow `<type>/<short-kebab-description>`, using the same types as commits:

  | Prefix                    | Example                       |
  | ------------------------- | ----------------------------- |
  | `feat/`                   | `feat/pubmed-source`          |
  | `fix/`                    | `fix/duplicate-notifications` |
  | `docs/`                   | `docs/self-hosting-guide`     |
  | `refactor/`               | `refactor/watch-runner`       |
  | `test/`                   | `test/scheduler`              |
  | `chore/`, `ci/`, `build/` | `ci/cache-dependencies`       |

- Keep your branch up to date by **rebasing** on `master` (`git pull --rebase origin master`) rather than merging `master` into it.
- Delete the branch once it is merged.
- Since there is no staging, test your changes on your own development bot and test server before opening the PR.

## Commits

Commits follow [Conventional Commits](https://www.conventionalcommits.org/). They are checked by the `commit-msg` hook locally and by CI on pull requests.

```
<type>(<optional scope>): <description>

[optional body]

[optional footer(s)]
```

- **Types**: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`
- **Scopes** (optional): `bot`, `watch`, `sources`, `serpapi`, `antcat`, `db`, `i18n`, `ci`, …
- **Description**: in English, imperative mood, starting with a lowercase letter, no trailing period (`add`, not `Added` or `Adds`)
- One logical change per commit; the body explains _why_ when it is not obvious
- Breaking changes: add `!` after the type (`feat!: …`) and a `BREAKING CHANGE:` footer

Examples:

```
feat(sources): add PubMed source
fix(watch): skip channels deleted on Discord
refactor: replace all logging with tracing
docs: add CONTRIBUTING guide
```

### Git hooks

Enabled with `git config core.hooksPath .githooks`:

- **pre-commit**: rejects unformatted code (`cargo fmt --check`)
- **commit-msg**: rejects messages that do not follow Conventional Commits

Do not bypass them with `--no-verify`.

## Pull requests

1. Open the PR against `master`, with a Conventional Commits title (e.g. `feat(sources): add PubMed source`).
2. Describe what changes and why, and how you tested it. Add screenshots for any change to embeds or messages.
3. CI must pass: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` (including database tests against PostgreSQL), and commit messages.
4. Keep PRs small and focused; open an issue first for larger changes.
5. Remember that **merging deploys to production**: migrations run at the next startup and command changes are registered immediately.

## Code conventions

- **No warnings**: code must pass `cargo clippy --all-targets -- -D warnings` and `cargo fmt`.
- **No `unwrap()` / `expect()` outside tests**, except for invariants that cannot fail (e.g. a constant regex). Propagate errors with `?` and `anyhow::Context`.
- **No `unsafe`.**
- **Errors**: functions return `anyhow::Result`. Command errors are logged and answered with a generic localized message by `bot::on_error`; do not report them by hand.
- **Logging**: use `tracing` with structured fields, never `println!`:

  ```rust
  tracing::info!(guild_id = %guild.id, count, "Articles posted");
  ```

  Never log tokens, API keys, or URLs that contain them.

- **i18n**: every user-facing string (embeds, replies, modals) goes through `i18n::t` / `i18n::tr`; no string literals. Add new keys to `locales/en.json` first (reference), then `locales/fr.json`. A test fails if the two files diverge or if a value is empty.
- **SQL**: queries live in `src/db/`, one file per table, with bound parameters (`$1`) only; never interpolate user input into SQL. Tables and columns keep the camelCase names inherited from the original schema (`"Guild"."cronSchedule"`).
- **SerpApi quota**: one SerpApi request per watch channel and run, keywords joined with `OR`. Do not introduce per-keyword requests.
- **Secrets**: SerpApi keys are stored encrypted (`crypto.rs`); the format must stay compatible with existing values.

## Common tasks

### Add a source

1. Create `src/sources/my_source.rs` with a struct implementing the `Source` trait:

   ```rust
   pub trait Source {
       async fn search(&self, guild: &Guild, keywords: &[String]) -> Result<Vec<NewArticle>>;
   }
   ```

   Use `http::get_json` for HTTP calls and give each article a stable `external_id` (deduplication relies on it).

2. In `src/sources/mod.rs`, add a `SourceKind` variant (with its `#[name]`), its `as_str` and `uses_keywords` values, a field in `Sources`, and the `match` arm in `Sources::search`. The compiler points at every place to update. The source then appears in `/watch sources`.

   Sources are enabled per watch channel. Keyword sources (`uses_keywords` = true) are queried once per channel with its keywords; the others are guild-wide feeds, queried once per run and posted to every channel that enables them.
3. Instantiate it in `main.rs`.
4. **Every source must come with tests**: put the parsing logic in plain functions and test them, and/or mock the API with `wiremock` (see `serpapi.rs`).
5. Document the source in the README and the Wiki.

### Add or change a slash command

1. Add a function with `#[poise::command(slash_command, ...)]` in `src/bot/commands/` (doc comment = command description). Subcommands are listed in `subcommands(...)`.
2. Register top-level commands in `src/bot/commands/mod.rs`.
3. Add the i18n keys used in responses.
4. Run `cargo run -- register --guild=ID` to see it on your test server.

Buttons and modals use a typed `CustomId` (`src/bot/custom_id.rs`) and are handled in `src/bot/components.rs`.

### Change the database schema

1. Add a new file in `migrations/` named `<YYYYMMDDHHMMSS>_<description>.sql`. **Never edit a migration that has already been merged.**
2. Update the matching repository in `src/db/` and its tests.
3. Migrations are applied automatically when the bot starts. Since merging deploys to production, they must be **backward compatible** with existing data (default values for new required columns, no destructive change without a data migration).

## Tests

```bash
cargo test
```

Unit tests live next to the code (`#[cfg(test)] mod tests`). They must not hit the network: mock HTTP APIs with `wiremock`.

Database tests (`src/db/tests.rs`) run only when `TEST_DATABASE_URL` points to a PostgreSQL server where the user may create databases; each test uses its own throwaway database. They always run in CI. To run them locally:

```bash
docker run -d --rm --name sw-pg -e POSTGRES_PASSWORD=test -p 5432:5432 postgres:17-alpine
TEST_DATABASE_URL=postgresql://postgres:test@localhost:5432/postgres cargo test
```

## Deployment

For reference (maintainers only): on every push to `master`, CI builds a release binary on Ubuntu 22.04 and the `deploy` job:

1. copies it to the VPS (`bin/scholarwatcher` in the repository checkout),
2. pulls the repository (for `ecosystem.config.cjs`),
3. registers the slash commands globally (`scholarwatcher register`),
4. restarts the bot with PM2 (`ecosystem.config.cjs`); migrations run at startup.

It can also be triggered manually from the Actions tab (`workflow_dispatch` on `master`). The VPS needs PM2 and a `.env` file, but no Rust toolchain.

See the [Self-Hosting](https://github.com/EAnathos/scholarWatcherForDiscord/wiki/Self-Hosting) page to run your own instance.

## License

By contributing, you agree that your contributions will be licensed under the [MIT License](LICENSE).
