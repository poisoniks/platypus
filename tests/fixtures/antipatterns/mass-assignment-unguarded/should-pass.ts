import { z } from 'zod';

const UpdateUserSchema = z.object({
  displayName: z.string().min(1).max(80),
  timezone: z.string(),
});

export async function updateUser(req: any, res: any, prisma: any) {
  const input = UpdateUserSchema.parse(req.body);
  const updated = await prisma.user.update({
    where: { id: req.params.id },
    data: { displayName: input.displayName, timezone: input.timezone },
    select: { id: true, displayName: true, timezone: true },
  });
  return res.json(updated);
}

export async function createOrder(req: any, res: any, OrderModel: any) {
  const { sku, quantity } = req.body;
  const order = await OrderModel.create({ sku, quantity });
  return res.status(201).json({ id: order.id });
}
