import https from 'node:https';

export const strictAgent = new https.Agent({
  rejectUnauthorized: true,
});

export function readTlsFlag() {
  return process.env.NODE_TLS_REJECT_UNAUTHORIZED !== '0';
}

export const defaultAgent = new https.Agent({ keepAlive: true });
