def retry_forever(op):
    while True:  # expect: unbounded-retry-loop
        try:
            return op()
        except Exception:
            continue


def recurse_forever(op):
    try:
        return op()
    except Exception:
        return recurse_forever(op)  # expect: unbounded-retry-loop
