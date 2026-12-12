import type { OrderEntity } from '../domain/should-flag';
import { z } from 'zod';

export function validateOrder(input: unknown): OrderEntity {
  return z.object({ id: z.string() }).parse(input);
}
