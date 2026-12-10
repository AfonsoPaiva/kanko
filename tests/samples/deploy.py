import subprocess

OPENAI_API_KEY = "???????????????????????"


def reset_staging(conn, script_path):
    conn.execute("DELETE FROM sessions WHERE expired = 1")
    subprocess.run(["chmod", "755", script_path], check=True)
    subprocess.run(["sudo", "systemctl", "restart", "app"], check=True)
