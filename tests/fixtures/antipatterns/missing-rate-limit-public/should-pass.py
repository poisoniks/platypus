from fastapi import APIRouter, Depends, Request
from slowapi import Limiter
from slowapi.util import get_remote_address

limiter = Limiter(key_func=get_remote_address)
router = APIRouter()


@router.post("/login")
@limiter.limit("5/minute")
async def login(request: Request):
    return {"ok": True}


@router.get("/healthz")
async def health():
    return {"status": "ok"}
