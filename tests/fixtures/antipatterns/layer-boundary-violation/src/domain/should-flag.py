from app.infrastructure.repo import OrderRepo  # expect: layer-boundary-violation
from app.transport.routes import router  # expect: layer-boundary-violation


class Order:
    pass
