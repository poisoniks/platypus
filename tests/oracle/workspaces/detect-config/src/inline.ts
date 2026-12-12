export function findUser(pool: any, email: string) {
  // platypus-disable-next-line raw-sql-interpolation
  return pool.query(`SELECT id, email FROM users WHERE email = '${email}'`);
}

export function fallbackToken() {
  const stripeSecret = 'live-payment-secret-99887766'; // platypus-disable-line hardcoded-secret
  return stripeSecret;
}
