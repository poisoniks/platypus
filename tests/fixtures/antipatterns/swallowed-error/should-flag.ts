export async function parseConfig(raw: string) {
  try {
    return JSON.parse(raw);
  } catch (err) {} // expect: swallowed-error
}

export async function notifyAudit(send: () => Promise<void>) {
  try {
    await send();
  } catch {
    // ignore // expect: swallowed-error
  }
}

export function fireAndForget(p: Promise<unknown>) {
  return p.catch(() => {}); // expect: swallowed-error
}

export function fallbackNull(p: Promise<unknown>) {
  return p.catch(() => null); // expect: swallowed-error
}
