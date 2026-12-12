from fastapi import HTTPException
from fastapi.responses import JSONResponse


def handler_one(ok: bool):
    if not ok:
        return JSONResponse(status_code=400, content={"error": "bad input"})


def handler_two(found: bool):
    if not found:
        return JSONResponse(status_code=404, content={"detail": "missing"})  # expect: inconsistent-error-envelope
