import logging

logger = logging.getLogger(__name__)


def login(email: str, password: str, token: str):
    logger.info("login for %s password=%s", email, password)  # expect: logged-sensitive-field
    print("debug token", token)  # expect: logged-sensitive-field
