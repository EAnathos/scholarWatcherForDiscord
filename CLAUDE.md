# ScholarWatcherForDiscord

Discord bot for automated bibliographic monitoring, written in Rust. Watches Google Scholar (via SerpApi) and AntCat for new publications matching user-defined keywords and posts notifications to configured channels. Supports multiple watch channels per guild, each with its own keyword list.

## Commands

- `cargo run` — run the bot (reads `.env`, applies migrations at startup)
- `cargo run -- register --guild=ID` — register slash commands on a single guild (instant)
- `cargo run -- register` — register slash commands globally
- `cargo test` — run tests (DB tests need `TEST_DATABASE_URL`, see CONTRIBUTING.md)
- `cargo clippy --all-targets -- -D warnings` — lint
- `cargo fmt` — format
- `pm2 restart scholarwatcher` — restart the bot in production (see `ecosystem.config.cjs`; CI deploys `bin/scholarwatcher`)

## Architecture

```
bot (poise/serenity) → watch (runner, scheduler) → sources (SerpApi, AntCat) → db (sqlx, PostgreSQL)
```

## Conventions

- All user-facing strings go through `i18n::t` / `i18n::tr` — no string literals in embeds or command responses
- New strings must be added to `locales/en.json` first (reference), then `locales/fr.json`
- Each source implements the `Source` trait in `src/sources/mod.rs`, has a `SourceKind` variant, and comes with tests
- SQL lives in `src/db/` (one file per table), bound parameters only; tables keep their camelCase names
- Schema changes go in a new file in `migrations/`; never edit a merged migration
- No warnings (`clippy -D warnings`), no `unsafe`, errors via `anyhow`
- Logging with `tracing` structured fields; never log tokens or API keys
- One SerpApi request per watch channel per run (batch keywords with OR) to preserve quota
- Conventional Commits, branches `<type>/<description>`, PRs to `master` (= production, auto-deployed)
