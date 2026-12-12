export async function placeOrder(prisma: any, orderInput: any) {
  return prisma.$transaction(async (tx: any) => {
    const order = await tx.order.create({ data: { totalCents: orderInput.totalCents } });
    await fetch('https://payments.internal/charge', { // expect: transaction-external-io
      method: 'POST',
      signal: AbortSignal.timeout(3000),
      body: JSON.stringify({ orderId: order.id }),
    });
    return order;
  });
}

export async function confirmAndNotify(db: any, mailer: any, id: string) {
  return db.transaction(async (tx: any) => {
    await tx.order.update({ where: { id }, data: { confirmed: true } });
    await mailer.sendMail({ to: 'user@example.com', subject: 'Confirmed' }); // expect: transaction-external-io
  });
}
