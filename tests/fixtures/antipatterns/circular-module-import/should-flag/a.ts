import { runB } from './b'; // expect: circular-module-import

export function runA() {
  return runB();
}
