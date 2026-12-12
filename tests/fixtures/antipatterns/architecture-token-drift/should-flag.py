import uuid
import requests


def new_payment_id():
    return str(uuid.uuid4())  # expect: architecture-token-drift


def fetch_gateway(url: str):
    return requests.get(url, timeout=None)  # expect: architecture-token-drift
