export function getUser(req: any, res: any) {
  if (!req.params.id) {
    return res.status(400).json({ error: 'missing id' });
  }
  if (!req.user) {
    return res.status(401).json({ message: 'unauthorized' }); // expect: inconsistent-error-envelope
  }
  return res.status(404).send('not found'); // expect: inconsistent-error-envelope
}
