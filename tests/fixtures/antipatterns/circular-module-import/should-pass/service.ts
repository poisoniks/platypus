import { loadOrder } from './repo';

export function getOrder(id: string) {
  return loadOrder(id);
}
