require "fileutils"

def prune_and_lock(db, archive_path)
  db.exec("DELETE FROM audit_logs WHERE created_at < NOW() - INTERVAL '90 days'")
  FileUtils.chmod(0o600, archive_path)
end
