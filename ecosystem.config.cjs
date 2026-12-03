// PM2 process file (production). The binary is deployed to ./bin by CI and
// reads its configuration from ./.env.
module.exports = {
  apps: [
    {
      name: 'scholarwatcher',
      script: './bin/scholarwatcher',
      interpreter: 'none',
      cwd: __dirname,
      kill_timeout: 10000,
    },
  ],
};
