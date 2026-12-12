function problem(res: any, status: number, title: string, detail: string) {
  return res.status(status).json({
    type: 'https://errors.example.com/problem',
    title,
    status,
    detail,
  });
}

export function getUser(req: any, res: any) {
  if (!req.params.id) {
    return problem(res, 400, 'Bad Request', 'missing id');
  }
  if (!req.user) {
    return res.status(401).json({ type: 'about:blank', title: 'Unauthorized', status: 401, detail: 'auth required' });
  }
  return res.status(200).json({ id: req.params.id });
}
