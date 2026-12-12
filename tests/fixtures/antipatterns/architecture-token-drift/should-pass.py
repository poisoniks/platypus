import requests
from uuid_extensions import uuid7


def new_payment_id():
    return str(uuid7())


def fetch_gateway(url: str):
    return requests.get(url, timeout=5.0)
