import { formatResponse } from '../transport/http';

export function createOrder(orderId: string) {
  console.log('creating order', orderId);
  return formatResponse({ orderId });
}
