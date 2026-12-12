import httpx
import requests


def fetch_profile(url: str):
    return requests.get(url, timeout=5.0)


async def post_event(url: str, payload: dict):
    async with httpx.AsyncClient(timeout=5.0) as client:
        return await client.post(url, json=payload)


def fetch_direct(url: str):
    return httpx.get(url, timeout=3.0)
