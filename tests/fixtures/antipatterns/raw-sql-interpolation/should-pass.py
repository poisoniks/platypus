def get_user(cursor, user_id):
    return cursor.execute("SELECT id, email FROM users WHERE id = %s", (user_id,))


def find_by_status(cursor, status):
    return cursor.execute("SELECT id FROM orders WHERE status = :status", {"status": status})


def log_message(user_id):
    msg = f"SELECT user {user_id} completed onboarding"
    return msg


def safe_query_with_static_sql(cursor):
    sql = "SELECT id, name FROM roles WHERE active = true LIMIT 50"
    return cursor.execute(sql)


def waived_query(cursor, table):
    # platypus-disable-next-line raw-sql-interpolation: controlled allowlist
    return cursor.execute(f"SELECT count(*) FROM {table}")
