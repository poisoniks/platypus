import subprocess
import time
import requests


async def wait_and_fetch(url: str):
    time.sleep(2)  # expect: blocking-io-in-async
    return requests.get(url, timeout=5)  # expect: blocking-io-in-async


async def run_check():
    return subprocess.run(["ls", "-la"], capture_output=True)  # expect: blocking-io-in-async
