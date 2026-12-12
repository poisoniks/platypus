def list_orders(session, Order):
    return session.query(Order).filter(Order.status == "paid").all()  # expect: unbounded-select


def list_all_users(User):
    return User.objects.all()  # expect: unbounded-select
