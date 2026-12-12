export function load(db: any, id: string) {
  return db.query(`SELECT * FROM users WHERE id = ${id}`); // platypus-disable-line raw-sql-interpolation, swallowed-error
}
// platypus-disable-next-line swallowed-error
export function safe() { return 1; }
// platypus-disable-next-line swallowed-error
export function fail() { try { return 1; } catch {} }
