export async function updateUser(req: any, res: any, prisma: any) {
  const updated = await prisma.user.update({ where: { id: req.params.id }, data: req.body }); // expect: mass-assignment-unguarded
  return res.json(updated);
}

export async function createOrder(req: any, res: any, OrderModel: any) {
  const order = await OrderModel.create(req.body); // expect: mass-assignment-unguarded
  return res.status(201).json(order);
}

export function patchProfile(req: any, profile: any) {
  Object.assign(profile, req.body); // expect: mass-assignment-unguarded
  return profile;
}
