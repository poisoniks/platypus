import jwt from 'jsonwebtoken';
import { decodeJwt } from 'jose';

export function readClaims(token: string) {
  return jwt.decode(token); // expect: jwt-unverified-decode
}

export function extractSub(token: string) {
  return decodeJwt(token); // expect: jwt-unverified-decode
}

export function verifyNone(token: string, secret: string) {
  return jwt.verify(token, secret, { algorithms: ['none'] }); // expect: jwt-unverified-decode
}
