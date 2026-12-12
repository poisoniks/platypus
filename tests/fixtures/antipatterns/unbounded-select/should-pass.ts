export async function listOrders(prisma: any, cursor?: string) {
  return prisma.order.findMany({
    where: { status: 'paid' },
    take: 50,
    ...(cursor ? { cursor: { id: cursor }, skip: 1 } : {}),
  });
}

export async function listUsers(UserModel: any) {
  return UserModel.findAll({ limit: 100 });
}

export async function getUser(prisma: any, id: string) {
  return prisma.user.findUnique({ where: { id }, select: { id: true, name: true } });
}
