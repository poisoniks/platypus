async def create_user(request, session, User):
    user = User(**await request.json())  # expect: mass-assignment-unguarded
    session.add(user)
    return user


def update_account(request, account):
    for k, v in request.data.items():
        setattr(account, k, v)  # expect: mass-assignment-unguarded
    return account
