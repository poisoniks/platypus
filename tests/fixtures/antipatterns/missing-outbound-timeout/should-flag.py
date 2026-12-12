import httpx
import requests


def fetch_profile(url: str):
    return requests.get(url)  # expect: missing-outbound-timeout


async def post_event(url: str, payload: dict):
    async with httpx.AsyncClient() as client:
        return await client.post(url, json=payload)  # expect: missing-outbound-timeout


def fetch_direct(url: str):
    return httpx.get(url)  # expect: missing-outbound-timeout
