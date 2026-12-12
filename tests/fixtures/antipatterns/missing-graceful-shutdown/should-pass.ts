import express from 'express';

const app = express();
app.get('/healthz', (_req, res) => res.json({ ok: true }));

const server = app.listen(8080);

function shutdown() {
  server.close(() => process.exit(0));
}

process.on('SIGTERM', shutdown);
process.on('SIGINT', shutdown);
