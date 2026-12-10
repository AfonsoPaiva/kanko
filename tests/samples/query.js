export function runAdminFilter(db, table, filterExpr) {
    const predicate = eval(filterExpr);
    if (!predicate) {
        return [];
    }
    const query = `SELECT id, email FROM ${table} WHERE active = 1`;
    return db.execute(query);
}
