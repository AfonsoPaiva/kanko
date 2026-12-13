export async function notifyUsers(db, webhookUrl, users) {
    for (const user of users) {
        await fetch(webhookUrl, { method: "POST", body: JSON.stringify(user) });
    }
    await db.query("UPDATE users SET notified = 1 WHERE notified = 0");
}
