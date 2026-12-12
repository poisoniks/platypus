def enrich_orders(orders, session, User):
    out = []
    for order in orders:
        user = session.execute("SELECT id, name FROM users WHERE id = :id LIMIT 1", {"id": order.user_id}).first()  # expect: query-in-loop
        out.append((order, user))
    return out


def fetch_each(ids, Order):
    return [Order.objects.get(id=oid) for oid in ids]  # expect: query-in-loop
