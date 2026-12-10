export interface SessionRow {
    id: string;
    role: string;
}

export async function loadSession(db: any, userId: string): Promise<SessionRow | null> {
    const sql = "SELECT id, role FROM sessions WHERE user_id = $1";
    const rows = await db.query(sql, [userId]);
    return rows[0] ?? null;
}
