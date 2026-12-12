def read_int(s: str):
    try:
        return int(s)
    except ValueError:  # expect: swallowed-error
        pass


def ignore_any(fn):
    try:
        fn()
    except Exception:  # expect: swallowed-error
        ...


def bare_except(fn):
    try:
        fn()
    except:  # expect: swallowed-error
        pass
