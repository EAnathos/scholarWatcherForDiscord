-- Baseline schema, equivalent to the former Prisma migrations (2026-08 → 2026-08-24).
-- Idempotent: it is a no-op on databases created by Prisma, and creates the
-- full schema on a fresh database. The legacy "_prisma_migrations" table is unused.

CREATE TABLE IF NOT EXISTS "Guild" (
    "id"              TEXT         NOT NULL,
    "cronSchedule"    TEXT         NOT NULL DEFAULT '0 4 * * *',
    "language"        TEXT         NOT NULL DEFAULT 'en',
    "enabled"         BOOLEAN      NOT NULL DEFAULT true,
    "createdAt"       TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt"       TIMESTAMP(3) NOT NULL,
    "sources"         TEXT         NOT NULL DEFAULT 'serpapi',
    "antcatLastRefId" INTEGER      NOT NULL DEFAULT 144725,
    "serpApiKey"      TEXT,
    CONSTRAINT "Guild_pkey" PRIMARY KEY ("id")
);

CREATE TABLE IF NOT EXISTS "WatchChannel" (
    "id"        SERIAL       NOT NULL,
    "guildId"   TEXT         NOT NULL,
    "channelId" TEXT         NOT NULL,
    "name"      TEXT,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "WatchChannel_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "WatchChannel_guildId_fkey" FOREIGN KEY ("guildId")
        REFERENCES "Guild"("id") ON DELETE CASCADE ON UPDATE CASCADE
);
CREATE UNIQUE INDEX IF NOT EXISTS "WatchChannel_guildId_channelId_key"
    ON "WatchChannel"("guildId", "channelId");

CREATE TABLE IF NOT EXISTS "Keyword" (
    "id"             SERIAL       NOT NULL,
    "value"          TEXT         NOT NULL,
    "createdAt"      TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "watchChannelId" INTEGER      NOT NULL,
    CONSTRAINT "Keyword_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "Keyword_watchChannelId_fkey" FOREIGN KEY ("watchChannelId")
        REFERENCES "WatchChannel"("id") ON DELETE CASCADE ON UPDATE CASCADE
);
CREATE UNIQUE INDEX IF NOT EXISTS "Keyword_watchChannelId_value_key"
    ON "Keyword"("watchChannelId", "value");

CREATE TABLE IF NOT EXISTS "Article" (
    "id"         SERIAL       NOT NULL,
    "guildId"    TEXT         NOT NULL,
    "externalId" TEXT         NOT NULL,
    "source"     TEXT         NOT NULL,
    "title"      TEXT         NOT NULL,
    "authors"    TEXT,
    "year"       INTEGER,
    "link"       TEXT         NOT NULL,
    "doi"        TEXT,
    "notifiedAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CONSTRAINT "Article_pkey" PRIMARY KEY ("id"),
    CONSTRAINT "Article_guildId_fkey" FOREIGN KEY ("guildId")
        REFERENCES "Guild"("id") ON DELETE CASCADE ON UPDATE CASCADE
);
CREATE UNIQUE INDEX IF NOT EXISTS "Article_guildId_externalId_key"
    ON "Article"("guildId", "externalId");
CREATE INDEX IF NOT EXISTS "Article_guildId_title_idx"
    ON "Article"("guildId", "title");
