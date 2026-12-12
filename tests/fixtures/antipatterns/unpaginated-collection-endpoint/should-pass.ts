import express from 'express';

const router = express.Router();

router.get('/users', async (req, res) => {
  const limit = Math.min(Number(req.query.limit ?? 20), 100);
  const cursor = typeof req.query.cursor === 'string' ? req.query.cursor : undefined;
  return res.json({ items: [], nextCursor: cursor, limit });
});

router.get('/users/:id', async (req, res) => {
  return res.json({ id: req.params.id });
});

router.get('/healthz', async (_req, res) => {
  return res.json({ status: 'ok' });
});
