import jwt


def verify_token(token: str, public_key: str):
    return jwt.decode(
        token,
        public_key,
        algorithms=["RS256"],
        audience="billing-api",
        issuer="https://auth.example.com",
    )


def verify_explicit_true(token: str, secret: str):
    return jwt.decode(
        token,
        secret,
        algorithms=["HS256"],
        options={"verify_signature": True},
    )


def decode_bytes(raw: bytes) -> str:
    return raw.decode("utf-8")
