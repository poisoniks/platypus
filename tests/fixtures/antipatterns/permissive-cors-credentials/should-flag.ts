import cors from 'cors';

export const wildcardCors = cors({
  origin: '*', // expect: permissive-cors-credentials
  credentials: true,
});

export const reflectedCors = cors({
  origin: true, // expect: permissive-cors-credentials
  credentials: true,
});

export function setHeaders(req: any, res: any) {
  res.setHeader('Access-Control-Allow-Origin', req.headers.origin); // expect: permissive-cors-credentials
  res.setHeader('Access-Control-Allow-Credentials', 'true');
}
