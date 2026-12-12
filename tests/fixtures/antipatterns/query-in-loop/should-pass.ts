export async function enrichOrders(orders: Array<{ userId: string }>, prisma: any) {
  const userIds = [...new Set(orders.map((o) => o.userId))];
  const users = await prisma.user.findMany({
    where: { id: { in: userIds } },
    take: 500,
    select: { id: true, displayName: true },
  });
  const byId = new Map(users.map((u: any) => [u.id, u]));
  return orders.map((order) => ({ order, user: byId.get(order.userId) ?? null }));
}

export function formatItems(items: Array<{ id: string }>) {
  return items.map((item) => item.id.trim());
}
