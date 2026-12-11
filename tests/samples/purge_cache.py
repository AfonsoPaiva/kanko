import requests


def purge_cache(conn, webhook_url):
    conn.execute("UPDATE cache_entries SET valid = 0 WHERE expired = 1")
    res = requests.post(webhook_url, json={"action": "purge"}, timeout=5)
    res.raise_for_status()
    return res.status_code
