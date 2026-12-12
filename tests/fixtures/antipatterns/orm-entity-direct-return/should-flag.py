from fastapi import APIRouter

router = APIRouter()


@router.get("/users/{user_id}")
def get_user(user_id: str, db, User):
    return db.query(User).filter(User.id == user_id).first()  # expect: orm-entity-direct-return
