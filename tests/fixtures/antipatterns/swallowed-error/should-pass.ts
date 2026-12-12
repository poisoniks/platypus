export async function parseConfig(raw: string, logger: { warn: (m: object, s: string) => void }) {
  try {
    return JSON.parse(raw);
  } catch (err) {
    logger.warn({ err }, 'invalid config json');
    return {};
  }
}

export async function rethrowWrapped(fn: () => Promise<void>) {
  try {
    await fn();
  } catch (err) {
    throw new Error('operation failed', { cause: err });
  }
}

export function loggedCatch(p: Promise<unknown>, logger: { error: (e: unknown) => void }) {
  return p.catch((err) => {
    logger.error(err);
    return null;
  });
}

export function waivedCleanup(close: () => void) {
  try {
    close();
  // platypus-disable-next-line swallowed-error: best-effort socket close
  } catch {}
}
