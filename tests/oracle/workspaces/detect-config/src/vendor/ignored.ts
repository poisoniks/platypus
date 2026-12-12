export function legacyLookup(pool: any, id: string) {
  return pool.query(`SELECT * FROM legacy_orders WHERE id = '${id}'`);
}
