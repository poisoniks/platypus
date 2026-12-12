const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

export async function retryWithBudget(fn: () => Promise<string>, maxAttempts = 3) {
  for (let attempt = 1; attempt <= maxAttempts; attempt++) {
    try {
      return await fn();
    } catch (err) {
      if (attempt === maxAttempts) throw err;
      await sleep(100 * 2 ** attempt);
    }
  }
  throw new Error('unreachable');
}

export async function recursiveWithDepth(fn: () => Promise<string>, remaining = 3): Promise<string> {
  try {
    return await fn();
  } catch (err) {
    if (remaining <= 0) throw err;
    await sleep(50);
    return recursiveWithDepth(fn, remaining - 1);
  }
}
