import express from 'express';

const router = express.Router();

router.post('/login', async (req, res) => { // expect: missing-rate-limit-public
  res.json({ ok: true });
});

router.post('/auth/register', async (req, res) => { // expect: missing-rate-limit-public
  res.status(201).json({ ok: true });
});

router.post('/forgot-password', async (req, res) => { // expect: missing-rate-limit-public
  res.json({ sent: true });
});
