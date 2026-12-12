import logging

logger = logging.getLogger(__name__)


def read_int(s: str):
    try:
        return int(s)
    except ValueError as exc:
        logger.warning("invalid int %s: %s", s, exc)
        return None


def rethrow_context(fn):
    try:
        return fn()
    except RuntimeError:
        logger.exception("runtime failure")
        raise


def explicit_return(d: dict, key: str):
    try:
        return d[key]
    except KeyError:
        return "default"
