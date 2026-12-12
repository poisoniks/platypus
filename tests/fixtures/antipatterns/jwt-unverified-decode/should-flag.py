import jwt


def parse_unverified(token: str):
    return jwt.decode(token, options={"verify_signature": False})  # expect: jwt-unverified-decode


def parse_legacy(token: str, key: str):
    return jwt.decode(token, key, verify=False)  # expect: jwt-unverified-decode


def parse_none_alg(token: str):
    return jwt.decode(token, algorithms=["none"])  # expect: jwt-unverified-decode
