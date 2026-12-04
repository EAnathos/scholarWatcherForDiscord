# ScholarWatcherForDiscord

> Automated bibliographic monitoring bot for Discord — track new scientific publications across any field.

[![CI](https://github.com/EAnathos/scholarWatcherForDiscord/actions/workflows/ci.yml/badge.svg)](https://github.com/EAnathos/scholarWatcherForDiscord/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/rust-2024-orange)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

ScholarWatcherForDiscord monitors Google Scholar (via [SerpApi](https://serpapi.com)) for new publications matching your keywords and delivers them as Discord notifications. Each server configures its own keywords, schedule, and notification channels. The bot works for any research domain, from myrmecology to astrophysics.

## Features

- **Generic** — no hardcoded domain, everything is driven by keywords
- **Multiple sources** — Google Scholar via SerpApi (bring your own key), plus [AntCat](https://antcat.org) for new ant taxonomy references, enabled per channel
- **Multi-channel** — multiple watch channels per server, each with independent keywords
- **Multi-server** — each server has its own configuration
- **Bilingual** — English by default, French available per server
- **Deduplication** — articles are tracked to avoid repeat notifications
- **Customizable schedule** — daily hour or full cron expression
- **Easy self-hosting** — a single binary + any PostgreSQL (e.g. Neon), migrations applied at startup

![Keywords list](docs/screenshots/keywords-list.png)
![Notification embed](docs/screenshots/notification.png)

## Quick Start

See the **[Getting Started](https://github.com/EAnathos/scholarWatcherForDiscord/wiki/Getting-Started)** guide for full setup instructions.

1. Set your SerpApi key: `/watch apikey set`
2. Add a watch channel: `/watch channel add #channel`
3. Add keywords: `/keywords`
4. Enable the watch: `/watch toggle`

## Self-hosting in short

```bash
cargo build --release
cp .env.example .env                     # fill in the values
./target/release/scholarwatcher register # register slash commands (once, and after command changes)
./target/release/scholarwatcher          # run the bot
```

See the [Self-Hosting](https://github.com/EAnathos/scholarWatcherForDiscord/wiki/Self-Hosting) page for details.

## Documentation

Full documentation is available on the **[Wiki](https://github.com/EAnathos/scholarWatcherForDiscord/wiki)**:

- [Getting Started](https://github.com/EAnathos/scholarWatcherForDiscord/wiki/Getting-Started) — setup guide
- [Commands](https://github.com/EAnathos/scholarWatcherForDiscord/wiki/Commands) — full command reference
- [Self-Hosting](https://github.com/EAnathos/scholarWatcherForDiscord/wiki/Self-Hosting) — deployment guide
- [FAQ](https://github.com/EAnathos/scholarWatcherForDiscord/wiki/FAQ) — frequently asked questions

## Contributing

Contributions are welcome! Read **[CONTRIBUTING.md](CONTRIBUTING.md)** for the local setup, branch and commit rules, and code conventions.

## Legal

- [Privacy Policy](https://eanathos.github.io/scholarWatcherForDiscord/privacy.html)
- [Terms of Service](https://eanathos.github.io/scholarWatcherForDiscord/tos.html)

## License

[MIT](LICENSE)
