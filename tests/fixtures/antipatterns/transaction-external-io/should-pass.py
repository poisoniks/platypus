import requests


def transfer_and_notify(session, ledger_fn, outbox_fn, url: str):
    with session.begin():
        ledger_fn(session)
        outbox_fn(session)
    requests.post(url, json={"ok": True}, timeout=3)
