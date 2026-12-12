import pino from 'pino';
import { uuidv7 } from 'uuidv7';

const logger = pino();

export function makeId() {
  return uuidv7();
}

export async function listPayments(prisma: any, cursor?: string) {
  logger.info({ cursor }, 'listing payments');
  return prisma.payment.findMany({
    take: 20,
    ...(cursor ? { cursor: { id: cursor }, skip: 1 } : {}),
  });
}
