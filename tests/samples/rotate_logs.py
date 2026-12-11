import os


def rotate_logs(conn, log_file):
    conn.execute("DELETE FROM access_logs WHERE age_days > 30")
    os.chmod(log_file, 0o600)
    return log_file
