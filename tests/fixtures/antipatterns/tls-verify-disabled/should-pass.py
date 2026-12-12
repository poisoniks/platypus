import ssl
import httpx
import requests


def fetch_verified(url: str):
    return requests.get(url, verify=True, timeout=5)


def fetch_with_ca(url: str):
    return httpx.get(url, verify="/etc/ssl/certs/ca-bundle.crt", timeout=5.0)


def make_ctx():
    return ssl.create_default_context()
