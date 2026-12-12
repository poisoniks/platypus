from fastapi.responses import JSONResponse


def handler_one(ok: bool):
    if not ok:
        return JSONResponse(status_code=400, content={"title": "Bad Input", "status": 400, "detail": "invalid"})


def handler_two(found: bool):
    if not found:
        return JSONResponse(status_code=404, content={"title": "Not Found", "status": 404, "detail": "missing"})
