import express from 'express';
import rateLimit from 'express-rate-limit';

const router = express.Router();
const authLimiter = rateLimit({ windowMs: 60_000, max: 10 });

router.post('/login', authLimiter, async (req, res) => {
  res.json({ ok: true });
});

router.post('/register', authLimiter, async (req, res) => {
  res.status(201).json({ ok: true });
});

// Internal admin route (not a public/auth route)
router.get('/internal/stats', async (_req, res) => {
  res.json({ count: 1 });
});

// Router-wide rate limiter protects subsequent routes
const protectedRouter = express.Router();
protectedRouter.use(authLimiter);
protectedRouter.post('/reset-password', async (req, res) => {
  res.json({ ok: true });
});
