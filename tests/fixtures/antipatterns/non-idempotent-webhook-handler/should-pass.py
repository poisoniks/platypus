from fastapi import APIRouter

router = APIRouter()


@router.post("/webhooks/stripe")
async def stripe_webhook(payload: dict, db):
    event_id = payload["id"]
    if await db.processed_events.exists(idempotency_key=event_id):
        return {"ok": True, "dedup": True}
    await db.processed_events.insert(event_id)
    await db.orders.update({"id": payload["order_id"]}, {"paid": True})
    return {"ok": True}
