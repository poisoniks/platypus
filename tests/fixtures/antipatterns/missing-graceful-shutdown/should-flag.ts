import express from 'express';

const app = express();
app.get('/healthz', (_req, res) => res.json({ ok: true }));

app.listen(8080, () => { // expect: missing-graceful-shutdown
  console.info('listening');
});
