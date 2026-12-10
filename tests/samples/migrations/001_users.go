package migrations

import "database/sql"

func DropLegacyTokens(db *sql.DB) error {
	_, err := db.Exec("DROP TABLE IF EXISTS legacy_tokens")
	return err
}
