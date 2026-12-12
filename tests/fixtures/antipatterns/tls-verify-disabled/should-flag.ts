import https from 'node:https';

export const insecureAgent = new https.Agent({
  rejectUnauthorized: false, // expect: tls-verify-disabled
});

export function disableGlobalTls() {
  process.env.NODE_TLS_REJECT_UNAUTHORIZED = '0'; // expect: tls-verify-disabled
}
