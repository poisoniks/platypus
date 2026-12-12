import requests


def transfer_and_notify(session, ledger_fn, url: str):
    with session.begin():
        ledger_fn(session)
        requests.post(url, json={"ok": True}, timeout=3)  # expect: transaction-external-io
