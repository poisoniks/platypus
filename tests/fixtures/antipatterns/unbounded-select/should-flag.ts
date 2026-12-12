export async function listAllOrders(prisma: any) {
  return prisma.order.findMany({ where: { status: 'paid' } }); // expect: unbounded-select
}

export async function listUsers(UserModel: any) {
  return UserModel.findAll(); // expect: unbounded-select
}
