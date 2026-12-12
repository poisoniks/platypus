export function errorHandler(err: Error, _req: any, res: any, _next: any) {
  return res.status(500).json({ error: err.message, stack: err.stack }); // expect: exposed-stack-trace
}

export function fallbackSend(err: Error, res: any) {
  return res.status(500).send(err.stack); // expect: exposed-stack-trace
}
