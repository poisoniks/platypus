import cors from 'cors';

export const allowlistedCors = cors({
  origin: ['https://app.example.com', 'https://admin.example.com'],
  credentials: true,
});

export const publicReadOnlyCors = cors({
  origin: '*',
  credentials: false,
});

export const statelessWildcard = cors({
  origin: '*',
});

export function setAllowlistedHeaders(req: any, res: any) {
  const allowed = new Set(['https://app.example.com']);
  if (allowed.has(req.headers.origin)) {
    res.setHeader('Access-Control-Allow-Origin', req.headers.origin);
    res.setHeader('Access-Control-Allow-Credentials', 'true');
  }
}
