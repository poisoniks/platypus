from fastapi import APIRouter

router = APIRouter()


@router.post("/login")  # expect: missing-rate-limit-public
async def login():
    return {"ok": True}


@router.post("/auth/token")  # expect: missing-rate-limit-public
async def issue_token():
    return {"ok": True}
