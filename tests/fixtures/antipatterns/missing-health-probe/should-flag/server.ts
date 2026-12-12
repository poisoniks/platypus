import express from 'express';

const app = express();
app.get('/orders', (_req, res) => res.json([]));
app.listen(8080); // expect: missing-health-probe
