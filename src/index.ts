import './i18n/index.js';
import { createBot, HEALTH_FILE } from './discord/client.js';
import { env } from './config/env.js';
import { prisma } from './prisma/client.js';
import { createLogger } from './utils/logger.js';

const logger = createLogger('main');
import { unlinkSync } from 'node:fs';

async function main(): Promise<void> {
  logger.info('Starting ScholarWatcher bot…');

  await prisma.$connect();
  logger.info('Database connected');

  const { client } = createBot();
  await client.login(env.DISCORD_TOKEN);

  async function shutdown(): Promise<void> {
    logger.info('Shutting down…');
    await client.destroy();
    await prisma.$disconnect();
    try {
      unlinkSync(HEALTH_FILE);
    } catch {
      // health file may not exist
    }
    process.exit(0);
  }

  process.on('SIGINT', () => void shutdown());
  process.on('SIGTERM', () => void shutdown());
}

process.on('unhandledRejection', (error) => {
  logger.error({ error }, 'Unhandled rejection');
});

void main();
