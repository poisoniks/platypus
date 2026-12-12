from pydantic import BaseModel


class CreateUserPayload(BaseModel):
    email: str
    display_name: str


def create_user(payload: CreateUserPayload, session, User):
    user = User(email=payload.email, display_name=payload.display_name)
    session.add(user)
    return {"id": user.id}
