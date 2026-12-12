export async function enrichOrders(orders: Array<{ userId: string }>, prisma: any) {
  const result = [];
  for (const order of orders) {
    const user = await prisma.user.findUnique({ where: { id: order.userId } }); // expect: query-in-loop
    result.push({ order, user });
  }
  return result;
}

export async function loadProfiles(ids: string[], db: any) {
  return Promise.all(
    ids.map(async (id) => {
      return db.query('SELECT id, name FROM profiles WHERE id = $1 LIMIT 1', [id]); // expect: query-in-loop
    }),
  );
}
