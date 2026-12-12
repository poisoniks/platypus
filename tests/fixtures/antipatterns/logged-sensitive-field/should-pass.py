import logging

logger = logging.getLogger(__name__)


def login(user_id: str, request_id: str):
    logger.info("login user_id=%s request_id=%s", user_id, request_id)
    logger.warning("invalid credentials for user_id=%s", user_id)
