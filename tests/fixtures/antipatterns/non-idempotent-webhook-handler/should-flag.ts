import express from 'express';

const router = express.Router();

router.post('/webhooks/stripe', async (req, res) => { // expect: non-idempotent-webhook-handler
  const event = req.body;
  await db.invoice.update({ where: { id: event.data.invoiceId }, data: { status: 'paid' } });
  res.json({ received: true });
});

router.post('/hooks/billing', async (req, res) => { // expect: non-idempotent-webhook-handler
  await ledger.insert({ orderId: req.body.orderId, amountCents: req.body.amount });
  res.sendStatus(200);
});
