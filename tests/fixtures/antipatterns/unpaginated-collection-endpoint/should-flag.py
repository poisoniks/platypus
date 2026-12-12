from fastapi import APIRouter

router = APIRouter()


@router.get("/orders")  # expect: unpaginated-collection-endpoint
async def list_orders():
    return []
