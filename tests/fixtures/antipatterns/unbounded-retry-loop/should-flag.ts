export async function pollUntilSuccess(fn: () => Promise<Response>) {
  while (true) { // expect: unbounded-retry-loop
    try {
      return await fn();
    } catch {
      // retry forever
    }
  }
}

export async function recursiveRetry(fn: () => Promise<string>): Promise<string> {
  try {
    return await fn();
  } catch {
    return recursiveRetry(fn); // expect: unbounded-retry-loop
  }
}
