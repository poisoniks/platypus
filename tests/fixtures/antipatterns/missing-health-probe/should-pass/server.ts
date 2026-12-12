import express from 'express';

const app = express();
app.get('/healthz', (_req, res) => res.json({ status: 'ok' }));
app.get('/readyz', (_req, res) => res.json({ ready: true }));
app.get('/orders', (_req, res) => res.json([]));
app.listen(8080);
