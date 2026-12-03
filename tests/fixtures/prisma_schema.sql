-- Schema as created by the former Prisma migrations (prisma/migrations, 2026-08).
-- Used to check that the sqlx baseline migration is a no-op on production databases.

-- 20260804_000_init
-- CreateSchema
CREATE SCHEMA IF NOT EXISTS "public";

-- CreateTable
CREATE TABLE "Guild" (
    "id" TEXT NOT NULL,
    "channelId" TEXT,
    "cronSchedule" TEXT NOT NULL DEFAULT '0 4 * * *',
    "language" TEXT NOT NULL DEFAULT 'en',
    "enabled" BOOLEAN NOT NULL DEFAULT true,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt" TIMESTAMP(3) NOT NULL,

    CONSTRAINT "Guild_pkey" PRIMARY KEY ("id")
);

-- CreateTable
CREATE TABLE "Keyword" (
    "id" SERIAL NOT NULL,
    "guildId" TEXT NOT NULL,
    "value" TEXT NOT NULL,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "Keyword_pkey" PRIMARY KEY ("id")
);

-- CreateTable
CREATE TABLE "Article" (
    "id" SERIAL NOT NULL,
    "guildId" TEXT NOT NULL,
    "externalId" TEXT NOT NULL,
    "source" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    "authors" TEXT,
    "year" INTEGER,
    "link" TEXT NOT NULL,
    "doi" TEXT,
    "notifiedAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "Article_pkey" PRIMARY KEY ("id")
);

-- CreateIndex
CREATE UNIQUE INDEX "Keyword_guildId_value_key" ON "Keyword"("guildId", "value");

-- CreateIndex
CREATE INDEX "Article_guildId_title_idx" ON "Article"("guildId", "title");

-- CreateIndex
CREATE UNIQUE INDEX "Article_guildId_externalId_key" ON "Article"("guildId", "externalId");

-- AddForeignKey
ALTER TABLE "Keyword" ADD CONSTRAINT "Keyword_guildId_fkey" FOREIGN KEY ("guildId") REFERENCES "Guild"("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- AddForeignKey
ALTER TABLE "Article" ADD CONSTRAINT "Article_guildId_fkey" FOREIGN KEY ("guildId") REFERENCES "Guild"("id") ON DELETE CASCADE ON UPDATE CASCADE;


-- 20260804_001_add_sources
-- AlterTable
ALTER TABLE "Guild" ADD COLUMN "sources" TEXT NOT NULL DEFAULT 'serpapi';

-- 20260804_002_add_antcat_cursor
-- AlterTable
ALTER TABLE "Guild" ADD COLUMN "antcatLastRefId" INTEGER NOT NULL DEFAULT 144725;

-- 20260804_003_add_guild_serpapi_key
-- AlterTable
ALTER TABLE "Guild" ADD COLUMN "serpApiKey" TEXT;

-- 20260824_004_multi_channel
-- CreateTable
CREATE TABLE "WatchChannel" (
    "id" SERIAL NOT NULL,
    "guildId" TEXT NOT NULL,
    "channelId" TEXT NOT NULL,
    "name" TEXT,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "WatchChannel_pkey" PRIMARY KEY ("id")
);

-- CreateIndex
CREATE UNIQUE INDEX "WatchChannel_guildId_channelId_key" ON "WatchChannel"("guildId", "channelId");

-- AddForeignKey
ALTER TABLE "WatchChannel" ADD CONSTRAINT "WatchChannel_guildId_fkey" FOREIGN KEY ("guildId") REFERENCES "Guild"("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- Migrate existing data: create a WatchChannel for each guild that had a channelId
INSERT INTO "WatchChannel" ("guildId", "channelId")
SELECT "id", "channelId" FROM "Guild" WHERE "channelId" IS NOT NULL;

-- Add new column to Keyword
ALTER TABLE "Keyword" ADD COLUMN "watchChannelId" INTEGER;

-- Migrate keywords to their guild's WatchChannel
UPDATE "Keyword" k
SET "watchChannelId" = wc."id"
FROM "WatchChannel" wc
WHERE wc."guildId" = k."guildId";

-- Delete orphaned keywords (guilds that had no channelId)
DELETE FROM "Keyword" WHERE "watchChannelId" IS NULL;

-- Make watchChannelId non-nullable
ALTER TABLE "Keyword" ALTER COLUMN "watchChannelId" SET NOT NULL;

-- Drop old index and foreign key
DROP INDEX "Keyword_guildId_value_key";
ALTER TABLE "Keyword" DROP CONSTRAINT "Keyword_guildId_fkey";
ALTER TABLE "Keyword" DROP COLUMN "guildId";

-- Add new constraint and foreign key
CREATE UNIQUE INDEX "Keyword_watchChannelId_value_key" ON "Keyword"("watchChannelId", "value");
ALTER TABLE "Keyword" ADD CONSTRAINT "Keyword_watchChannelId_fkey" FOREIGN KEY ("watchChannelId") REFERENCES "WatchChannel"("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- Drop channelId from Guild
ALTER TABLE "Guild" DROP COLUMN "channelId";

-- Prisma's own bookkeeping table, left untouched by sqlx.
CREATE TABLE "_prisma_migrations" ("id" VARCHAR(36) PRIMARY KEY, "migration_name" VARCHAR(255) NOT NULL);
