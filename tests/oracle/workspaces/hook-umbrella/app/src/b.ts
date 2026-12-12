import { Pool } from 'pg';

const pool = new Pool();

export async function getAppItem(id: string) {
  console.log('app item', id);
  return pool.query(`SELECT id FROM app_items WHERE id = '${id}'`);
}
