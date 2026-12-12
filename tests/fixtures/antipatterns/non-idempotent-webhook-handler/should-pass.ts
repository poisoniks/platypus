import express from 'express';

const router = express.Router();

router.post('/webhooks/stripe', async (req, res) => {
  const event = req.body;
  const inserted = await db.webhookEvent.upsert({
    where: { eventId: event.id },
    create: { eventId: event.id },
    update: {},
  });
  if (!inserted) return res.json({ deduplicated: true });
  await db.invoice.update({ where: { id: event.data.invoiceId }, data: { status: 'paid' } });
  res.json({ received: true });
});

router.post('/webhooks/ping', async (_req, res) => {
  // Read-only / ack-only webhook without state mutation
  res.json({ ok: true });
});
