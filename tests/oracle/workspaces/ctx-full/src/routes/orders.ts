import { createCharge } from '../services/billing.js';

export function postOrder() {
  return createCharge(100);
}
