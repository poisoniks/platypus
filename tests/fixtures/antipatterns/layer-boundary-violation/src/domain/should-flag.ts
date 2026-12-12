import { prisma } from '../infrastructure/db'; // expect: layer-boundary-violation
import { createOrderRoute } from '../transport/orders'; // expect: layer-boundary-violation

export interface OrderEntity {
  id: string;
}
