export function createCharge(amountCents: number) {
  return { amountCents, status: 'pending' };
}
