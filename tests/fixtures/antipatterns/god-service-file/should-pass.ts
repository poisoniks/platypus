import { z } from 'zod';

const OrderInput = z.object({ sku: z.string(), qty: z.number().int().positive() });

export function parseOrder(raw: unknown) {
  return OrderInput.parse(raw);
}

export function calculateSubtotal(qty: number, unitCents: number) {
  return qty * unitCents;
}
