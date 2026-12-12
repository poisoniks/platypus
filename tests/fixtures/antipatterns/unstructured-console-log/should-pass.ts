import pino from 'pino';

const logger = pino();

export function createOrder(orderId: string) {
  logger.info({ orderId }, 'creating order');
}

// platypus-disable-next-line unstructured-console-log: startup banner
console.info('booting worker');
