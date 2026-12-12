import { randomUUID } from 'node:crypto';
import winston from 'winston'; // expect: architecture-token-drift

export function makeId() {
  return randomUUID(); // expect: architecture-token-drift
}

export async function listPayments(prisma: any, page: number) {
  return prisma.payment.findMany({ skip: page * 20, take: 20 }); // expect: architecture-token-drift
}
