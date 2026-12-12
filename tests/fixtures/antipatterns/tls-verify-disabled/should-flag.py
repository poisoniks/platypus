import ssl
import httpx
import requests


def fetch_legacy(url: str):
    return requests.get(url, verify=False, timeout=5)  # expect: tls-verify-disabled


def fetch_httpx(url: str):
    return httpx.get(url, verify=False, timeout=5.0)  # expect: tls-verify-disabled


def make_ctx():
    return ssl._create_unverified_context()  # expect: tls-verify-disabled
