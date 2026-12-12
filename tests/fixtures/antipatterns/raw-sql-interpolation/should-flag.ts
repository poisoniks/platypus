import { Pool } from 'pg';

const pool = new Pool();

export async function getUserByEmail(email: string) {
  return pool.query(`SELECT id, email FROM users WHERE email = '${email}'`); // expect: raw-sql-interpolation
}

export async function searchOrders(term: string, prisma: any) {
  return prisma.$queryRawUnsafe("SELECT * FROM orders WHERE note LIKE '%" + term + "%'"); // expect: raw-sql-interpolation
}

export async function deleteSession(knex: any, sid: string) {
  return knex.raw(`DELETE FROM sessions WHERE id = ${sid}`); // expect: raw-sql-interpolation
}

export async function runDynamic(db: any, table: string) {
  const sql = `SELECT id FROM ${table} LIMIT 10`;
  return db.execute(sql); // expect: raw-sql-interpolation
}
