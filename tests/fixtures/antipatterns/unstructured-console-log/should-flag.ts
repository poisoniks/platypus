export function createOrder(orderId: string) {
  console.log('creating order', orderId); // expect: unstructured-console-log
  console.error('order warning check'); // expect: unstructured-console-log
}
