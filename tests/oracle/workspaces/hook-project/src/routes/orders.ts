import { Pool } from 'pg';

const pool = new Pool();

export async function getOrder(orderId: string) {
  console.log('fetching order', orderId);
  return pool.query(`SELECT id, total_cents FROM orders WHERE id = '${orderId}'`);
}
