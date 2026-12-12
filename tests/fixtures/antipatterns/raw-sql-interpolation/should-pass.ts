import { Pool } from 'pg';

const pool = new Pool();

export async function getUserByEmail(email: string) {
  return pool.query('SELECT id, email FROM users WHERE email = $1', [email]);
}

export async function searchOrders(term: string, prisma: any) {
  return prisma.$queryRaw`SELECT id, total_cents FROM orders WHERE note = ${term} LIMIT 20`;
}

export function formatGreeting(name: string) {
  return `SELECT your plan carefully, ${name}!`;
}

export async function buildUrl(id: string) {
  const url = `https://api.example.com/select/${id}`;
  return fetch(url, { signal: AbortSignal.timeout(3000) });
}

export async function waivedLegacy(db: any, id: string) {
  // platypus-disable-next-line raw-sql-interpolation: verified internal migration helper
  return db.query(`SELECT * FROM legacy_items WHERE id = ${id}`);
}
