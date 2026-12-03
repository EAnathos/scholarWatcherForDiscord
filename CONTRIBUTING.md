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
- [Deployment](#deployment)

## Prerequisites

- **Node.js ≥ 22** (the project uses ESM, top-level `await` and `--env-file`)
- **PostgreSQL** — local instance or a free [Neon](https://neon.tech) database
- **A Discord application** dedicated to development — create one on the [Discord Developer Portal](https://discord.com/developers/applications), add a bot, and invite it to a test server with the `bot` and `applications.commands` scopes
- **A SerpApi key** (optional, only to test the Google Scholar source) — [serpapi.com](https://serpapi.com) has a free tier

> Never use the production bot token or database for development.

## Local setup

```bash
git clone https://github.com/EAnathos/scholarWatcherForDiscord.git
cd scholarWatcherForDiscord
npm install            # also installs the Git hooks (husky)
cp .env.example .env   # then fill in the values
```

Environment variables (validated at startup by `src/config/env.ts`):

| Variable         | Description                                                                          |
| ---------------- | ------------------------------------------------------------------------------------ |
| `DISCORD_TOKEN`  | Bot token of your development application                                            |
| `DISCORD_APP_ID` | Application ID of your development application                                       |
| `ENCRYPTION_KEY` | 64 hex characters, used to encrypt SerpApi keys stored in the database (AES-256-GCM) |
| `DATABASE_URL`   | PostgreSQL connection string                                                         |
| `LOG_LEVEL`      | `debug`, `info` (default), `warn` or `error`                                         |

Generate an encryption key with:

```bash
node -e "console.log(require('crypto').randomBytes(32).toString('hex'))"
```

Then initialize the database, register the slash commands on your test server and start the bot:

```bash
npm run prisma:migrate
npm run deploy:commands -- --guild=YOUR_TEST_GUILD_ID
npm run dev
```

Registering commands on a single guild is instant; global registration can take up to an hour to propagate.

### Available scripts

| Command                   | Description                                          |
| ------------------------- | ---------------------------------------------------- |
| `npm run dev`             | Start with hot reload (`tsx watch`)                  |
| `npm run build`           | Compile TypeScript to `dist/`                        |
| `npm run test`            | Run the test suite (Vitest)                          |
| `npm run test:watch`      | Run tests in watch mode                              |
| `npm run lint`            | Lint `src/` with ESLint                              |
| `npm run format`          | Format `src/` with Prettier                          |
| `npm run prisma:migrate`  | Create / apply migrations in development             |
| `npm run prisma:studio`   | Browse the database                                  |
| `npm run deploy:commands` | Register slash commands (`--guild=ID` for one guild) |

## Project structure

```
Discord (commands/interactions) → Core (services) → Sources (adapters) → Prisma (database)
```

```
src/
├── index.ts               # Entry point
├── config/env.ts          # Environment validation (Zod)
├── discord/
│   ├── client.ts          # Client, event and interaction routing
│   ├── deploy.ts          # Slash command registration
│   ├── commands/          # Slash commands (/help, /keywords, /watch)
│   └── interactions/      # Modal handlers
├── core/
│   ├── ConfigService.ts   # Guild / channel / keyword configuration
│   ├── WatchService.ts    # Cron scheduling and watch runs
│   └── DedupService.ts    # Article deduplication
├── sources/
│   ├── SourceAdapter.ts   # Adapter interface
│   ├── registry.ts        # Available sources
│   ├── SerpApiScholar.ts  # Google Scholar via SerpApi
│   └── AntCatAdapter.ts   # AntCat (ant taxonomy references)
├── i18n/ + locales/       # i18next setup, en.json (reference) and fr.json
├── prisma/client.ts       # Prisma client
└── utils/                 # Embeds, crypto, logger, fetch with retry
prisma/                    # Schema and migrations
tests/                     # Vitest tests
docs/                      # GitHub Pages site (landing page, privacy, ToS)
```

User documentation (setup, commands, self-hosting, FAQ) lives in the [Wiki](https://github.com/EAnathos/scholarWatcherForDiscord/wiki).

## Branches

There is **no `develop` branch**: the project has no pre-production environment, and **`master` is production**. Every push to `master` that passes CI is automatically deployed to the VPS.

- **Never push directly to `master`** — always go through a pull request.
- Create short-lived branches from an up-to-date `master`:

  ```bash
  git switch master && git pull
  git switch -c feat/short-description
  ```

- Branch names: `<type>/<short-kebab-description>`, using the same types as commits:

  | Prefix                    | Example                       |
  | ------------------------- | ----------------------------- |
  | `feat/`                   | `feat/pubmed-source`          |
  | `fix/`                    | `fix/duplicate-notifications` |
  | `docs/`                   | `docs/self-hosting-guide`     |
  | `refactor/`               | `refactor/watch-service`      |
  | `test/`                   | `test/dedup-service`          |
  | `chore/`, `ci/`, `build/` | `ci/node-24`                  |

- Keep your branch up to date by **rebasing** on `master` (`git pull --rebase origin master`) rather than merging `master` into it.
- Delete the branch once it is merged.
- Since there is no staging, test your changes on your own development bot and test server before opening the PR.

## Commits

Commits follow [Conventional Commits](https://www.conventionalcommits.org/) and are checked by **commitlint** in the `commit-msg` hook.

```
<type>(<optional scope>): <description>

[optional body]

[optional footer(s)]
```

- **Types**: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, `revert`
- **Scopes** (optional): `discord`, `core`, `sources`, `serpapi`, `antcat`, `i18n`, `prisma`, `lint`, …
- **Description**: in English, imperative mood, lowercase, no trailing period (`add`, not `Added` or `Adds`)
- One logical change per commit; the body explains _why_ when it is not obvious
- Breaking changes: add `!` after the type (`feat!: …`) and a `BREAKING CHANGE:` footer

Examples from the history:

```
feat: add /help command and GitHub Actions CI
fix: rename remaining ScholarWatch strings to ScholarWatcher
refactor: replace all logging with Pino child loggers
build(lint): migrate to ESLint flat config and fix lint errors
```

### Git hooks

Installed automatically by `npm install` (husky):

- **pre-commit**: `lint-staged` (Prettier + `eslint --fix` on staged files), then `tsc --noEmit`
- **commit-msg**: `commitlint`

Do not bypass them with `--no-verify`.

## Pull requests

1. Open the PR against `master`, with a Conventional Commits title (e.g. `feat(sources): add PubMed adapter`).
2. Describe what changes and why, and how you tested it. Add screenshots for any change to embeds or messages.
3. CI must pass: `npm run lint`, `npm run build`, `npm test`.
4. Keep PRs small and focused; open an issue first for larger changes.
5. Remember that **merging deploys to production**: database migrations and command changes go live immediately.

## Code conventions

- **TypeScript strict, no `any`** — use Prisma-generated types and Zod schemas.
- **Type imports**: use `import type` (enforced by `@typescript-eslint/consistent-type-imports`).
- **ESM**: relative imports end in `.js` (`import { t } from '../i18n/index.js'`).
- **Formatting**: Prettier (`.prettierrc`), applied automatically on commit.
- **Logging**: use a Pino child logger, never `console.log`:

  ```ts
  const logger = createLogger('my-module');
  logger.info({ guildId }, 'Something happened');
  ```

- **i18n**: every user-facing string (embeds, replies, modals) goes through `t(key, lang)` — no string literals. Add new keys to `src/locales/en.json` first (reference), then `src/locales/fr.json`. The `i18n-keys` test fails if the two files diverge or if a value is empty.
- **SerpApi quota**: one SerpApi request per run per guild — keywords are batched with `OR`. Do not introduce per-keyword requests.
- **Secrets**: SerpApi keys are stored encrypted (`utils/crypto.ts`); never log tokens or keys.

## Common tasks

### Add a source

1. Create `src/sources/MySource.ts` implementing `SourceAdapter`:

   ```ts
   export interface SourceAdapter {
     readonly name: string;
     search(keywords: string[], since: Date, guildId: string): Promise<RawArticle[]>;
   }
   ```

2. Use `fetchWithRetry` for HTTP calls and return `RawArticle` objects (deduplication is handled by `DedupService`).
3. Register it in `src/sources/registry.ts` — it then automatically appears in `/watch sources`.
4. Add `tests/my-source.test.ts` (mock `fetch` and Prisma; see `tests/antcat-adapter.test.ts`). **Every adapter must come with a test.**
5. Document the source in the README and the Wiki.

### Add or change a slash command

1. Create or edit a file in `src/discord/commands/` exporting `data` (the builder) and `execute`.
2. Register it in `src/discord/client.ts` (the `commands` map) and in `src/discord/deploy.ts`.
3. Add the i18n keys used in responses.
4. Run `npm run deploy:commands -- --guild=ID` to see it on your test server.

### Change the database schema

1. Edit `prisma/schema.prisma`.
2. Run `npm run prisma:migrate` and give the migration a descriptive name; commit the generated folder in `prisma/migrations/`.
3. Migrations are applied in production with `prisma migrate deploy` on merge: they must be **backward compatible** with existing data (default values for new required columns, no destructive change without a data migration).

### Tests

Tests live in `tests/` and use Vitest. Modules that read the environment need stubbed variables **before** being imported:

```ts
vi.stubEnv('DISCORD_TOKEN', 'test');
vi.stubEnv('DISCORD_APP_ID', 'test');
vi.stubEnv('ENCRYPTION_KEY', '0'.repeat(64));
vi.stubEnv('DATABASE_URL', 'postgresql://test:test@localhost:5432/test');

const { MySource } = await import('../src/sources/MySource.js');
```

Tests must not hit the network or a real database: mock `fetch` and `src/prisma/client.js`.

## Deployment

For reference (maintainers only): when CI passes on `master`, the `Deploy to VPS` workflow connects over SSH and runs `npm ci`, `prisma generate`, `npm run build`, `prisma migrate deploy`, registers the commands globally, then restarts the bot with PM2 (`ecosystem.config.cjs`). It can also be triggered manually from the Actions tab.

See the [Self-Hosting](https://github.com/EAnathos/scholarWatcherForDiscord/wiki/Self-Hosting) page to run your own instance.

## License

By contributing, you agree that your contributions will be licensed under the [MIT License](LICENSE).
