export async function placeOrder(prisma: any, orderInput: any) {
  const order = await prisma.$transaction(async (tx: any) => {
    const created = await tx.order.create({ data: { totalCents: orderInput.totalCents } });
    await tx.outboxEvent.create({ data: { topic: 'order.created', payload: { orderId: created.id } } });
    return created;
  });
  await fetch('https://payments.internal/charge', {
    method: 'POST',
    signal: AbortSignal.timeout(3000),
    body: JSON.stringify({ orderId: order.id }),
  });
  return order;
}
