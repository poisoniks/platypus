import asyncio
import httpx


def sync_startup_pause():
    import time
    time.sleep(0.5)


async def wait_and_fetch(url: str):
    await asyncio.sleep(2)
    async with httpx.AsyncClient(timeout=5.0) as client:
        return await client.get(url)


async def run_check():
    proc = await asyncio.create_subprocess_exec("ls", "-la")
    return await proc.wait()
