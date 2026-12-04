-- Sources are now enabled per watch channel instead of per guild, so that a
-- guild-wide feed such as AntCat goes only to the channels that want it.
-- Existing channels inherit their guild's sources.

ALTER TABLE "WatchChannel" ADD COLUMN "sources" TEXT NOT NULL DEFAULT 'serpapi';

UPDATE "WatchChannel" wc
SET "sources" = g."sources"
FROM "Guild" g
WHERE g."id" = wc."guildId";

ALTER TABLE "Guild" DROP COLUMN "sources";
