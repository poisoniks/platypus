def enrich_orders(orders, session, User):
    user_ids = list({o.user_id for o in orders})
    users = session.query(User).filter(User.id.in_(user_ids)).limit(500).all()
    by_id = {u.id: u for u in users}
    return [(o, by_id.get(o.user_id)) for o in orders]
