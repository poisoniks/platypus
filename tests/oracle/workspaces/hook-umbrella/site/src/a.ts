import { Pool } from 'pg';

const pool = new Pool();

export async function getSiteItem(id: string) {
  console.log('site item', id);
  return pool.query(`SELECT id FROM site_items WHERE id = '${id}'`);
}
