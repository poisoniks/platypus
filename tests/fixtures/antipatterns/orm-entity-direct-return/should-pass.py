from fastapi import APIRouter
from pydantic import BaseModel

router = APIRouter()


class UserOut(BaseModel):
    id: str
    email: str


@router.get("/users/{user_id}", response_model=UserOut)
def get_user(user_id: str, db, User):
    row = db.query(User).filter(User.id == user_id).first()
    return UserOut(id=row.id, email=row.email)
