#!/bin/sh
set -eu

psql "$DATABASE_URL" -c "DELETE FROM temp_jobs WHERE finished = true;"
chmod 750 /opt/app/run.sh
sudo systemctl reload app.service
