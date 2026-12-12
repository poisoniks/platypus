def list_orders(session, Order):
    return session.query(Order).filter(Order.status == "paid").limit(50).all()


def list_users(User):
    return User.objects.all()[:50]


def get_order(session, Order, oid):
    return session.query(Order).filter(Order.id == oid).first()
