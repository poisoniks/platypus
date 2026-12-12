export function authenticate(logger: any, email: string, password: string, req: any) {
  logger.info({ email, password }, 'login attempt'); // expect: logged-sensitive-field
  logger.debug({ headers: req.headers, apiKey: req.headers['x-api-key'] }, 'incoming'); // expect: logged-sensitive-field
  console.info('token=', req.body.accessToken); // expect: logged-sensitive-field
}
