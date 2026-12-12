import time


def retry_bounded(op, max_attempts=3):
    for attempt in range(max_attempts):
        try:
            return op()
        except RuntimeError:
            if attempt == max_attempts - 1:
                raise
            time.sleep(0.1 * (2 ** attempt))


def recurse_bounded(op, retries_left=3):
    try:
        return op()
    except RuntimeError:
        if retries_left <= 0:
            raise
        time.sleep(0.05)
        return recurse_bounded(op, retries_left - 1)
