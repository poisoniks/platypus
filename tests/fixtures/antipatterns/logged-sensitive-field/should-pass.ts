export function authenticate(logger: any, userId: string, requestId: string) {
  logger.info({ userId, requestId }, 'login attempt');
  logger.info({ hasAuthHeader: true, tokenType: 'bearer' }, 'auth metadata');
  logger.warn({ reason: 'password_mismatch' }, 'auth failed');
}
