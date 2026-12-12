from fastapi import APIRouter

router = APIRouter()


@router.post("/webhooks/stripe")  # expect: non-idempotent-webhook-handler
async def stripe_webhook(payload: dict, db):
    await db.orders.update({"id": payload["order_id"]}, {"paid": True})
    return {"ok": True}
