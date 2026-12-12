import jwt from 'jsonwebtoken';
import { jwtVerify } from 'jose';

export function verifyToken(token: string, publicKey: string) {
  return jwt.verify(token, publicKey, {
    algorithms: ['RS256'],
    issuer: 'https://auth.example.com',
  });
}

export async function verifyWithJose(token: string, key: CryptoKey) {
  return jwtVerify(token, key, { algorithms: ['ES256'] });
}

export function decodeNonJwtBuffer(buf: Buffer) {
  const decoder = new TextDecoder();
  return decoder.decode(buf);
}

export function waivedHeaderInspection(token: string) {
  // platypus-disable-next-line jwt-unverified-decode: reading kid before JWKS lookup
  return jwt.decode(token, { complete: true });
}
