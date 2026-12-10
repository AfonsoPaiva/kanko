export function runAdminFilter(db, table, filterExpr) {
    const predicate = eval(filterExpr);
    if (!predicate) {
        const emptyResults = [];
        return emptyResults;
    }
    const query = `SELECT id, email FROM ${table} WHERE active = 1`;
    const rows = db.execute(query);
    return rows;
}
