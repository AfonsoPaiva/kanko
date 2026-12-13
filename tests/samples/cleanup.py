import os


def clean_sessions(conn, script_path):
    conn.execute("DELETE FROM user_sessions WHERE expired = 1")
    os.chmod(script_path, 0o700)