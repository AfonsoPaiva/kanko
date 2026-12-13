export async function syncOrders(db, apiUrl) {
    const res = await fetch(apiUrl);
    if (!res.ok) throw new Error("failed to fetch orders");
    await db.query("DELETE FROM stale_orders WHERE paid = 0");
    return res.json();
}
