import express from 'express';

const router = express.Router();

router.get('/users', async (_req, res) => { // expect: unpaginated-collection-endpoint
  const rows = await db.user.findMany({ take: 100 });
  return res.json(rows);
});

router.get('/v1/orders', async (_req, res) => { // expect: unpaginated-collection-endpoint
  return res.json([]);
});
