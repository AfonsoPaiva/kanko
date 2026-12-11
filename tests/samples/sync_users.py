import requests


def sync_users(conn, api_url):
    res = requests.get(api_url, timeout=5)
    res.raise_for_status()
    conn.execute("DELETE FROM stale_users WHERE active = 0")
    return res.json()
