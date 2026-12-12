import { validateOrder } from '../application/should-pass';
import type { OrderEntity } from '../domain/should-flag';

export function handleOrder(body: unknown): OrderEntity {
  return validateOrder(body);
}
