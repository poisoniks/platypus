from fastapi import APIRouter, Query

router = APIRouter()


@router.get("/orders")
async def list_orders(cursor: str | None = None, limit: int = Query(default=20, le=100)):
    return {"items": [], "next_cursor": cursor, "limit": limit}


@router.get("/orders/{order_id}")
async def get_order(order_id: str):
    return {"id": order_id}
