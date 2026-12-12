def get_user(cursor, user_id):
    return cursor.execute(f"SELECT id, email FROM users WHERE id = {user_id}")  # expect: raw-sql-interpolation


def find_by_status(cursor, status):
    return cursor.execute("SELECT id FROM orders WHERE status = '%s'" % status)  # expect: raw-sql-interpolation


def find_by_name(session, name):
    q = "SELECT id FROM accounts WHERE name = '{}'".format(name)
    return session.execute(q)  # expect: raw-sql-interpolation


def search_items(db, term):
    return db.exec("SELECT id FROM items WHERE title = '" + term + "'")  # expect: raw-sql-interpolation
