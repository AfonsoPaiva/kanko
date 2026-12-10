-- Archive inactive accounts before purging old invites
UPDATE accounts SET status = 'archived' WHERE last_login < NOW() - INTERVAL '365 days';
DELETE FROM pending_invites WHERE expires_at < NOW();
