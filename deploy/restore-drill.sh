#!/usr/bin/env bash
# Proves that the newest backup can be restored (P81):
#   ./deploy/restore-drill.sh
# It restores into a throwaway PostgreSQL and never touches the running stack.
# It prints counts only, never the restored data.
set -euo pipefail
# A failed query inside $(...) must stop the script, not count as "no rows".
shopt -s inherit_errexit
export LC_ALL=C
cd "$(dirname "$0")"

# One random name for the temporary containers and the temporary volume.
drill=datenaow-drill-$(od -An -N6 -tx1 /dev/urandom | tr -d ' \n')

cleanup() {
  local code=$?
  trap - EXIT
  # A second Ctrl-C must not interrupt the cleanup.
  trap '' HUP INT TERM
  # -v: also the anonymous volume with the restored database.
  docker rm -fv "$drill-restic" "$drill" > /dev/null 2>&1 || true
  if ! docker volume rm "$drill" > /dev/null; then
    echo "FAILED to clean up. These hold decrypted personal data, remove them by hand:" >&2
    echo "  docker rm -fv $drill-restic $drill; docker volume rm $drill" >&2
    code=1
  fi
  exit "$code"
}

# A volume, not a host directory: restic restores files as root and as the
# backend's user, which an ordinary user could not delete afterwards.
docker volume create "$drill" > /dev/null
trap cleanup EXIT
# With a trap of its own, a signal waits for the running command: cleaning up
# earlier would leave a container behind that still works on the data.
trap 'exit 1' HUP INT TERM

# Tests only: a local repository directory, mounted at the same path.
extra=()
if [[ -n ${RESTIC_LOCAL_REPO:-} ]]; then
  extra=(-v "$RESTIC_LOCAL_REPO:$RESTIC_LOCAL_REPO")
fi

# --no-cache: everything must come from the repository, as on a new server.
docker run --rm --name "$drill-restic" --env-file "${BACKUP_ENV_FILE:-.env.backup}" \
  "${extra[@]}" \
  -v "$drill:/restore" \
  restic/restic:0.20.0 --no-cache restore latest --host datenaow --tag datenaow \
  --retry-lock 10m --target /restore

# Same version as in docker-compose.yml. No network, so no password is needed.
docker run -d --name "$drill" --network none \
  -e POSTGRES_USER=datenaow -e POSTGRES_DB=datenaow -e POSTGRES_HOST_AUTH_METHOD=trust \
  -v "$drill:/restore:ro" \
  postgres:18.7 > /dev/null

# Over TCP: while it initialises, the image runs a server on the socket only.
ready=false
for _ in {1..60}; do
  if docker exec "$drill" pg_isready -q -h 127.0.0.1 -U datenaow -d datenaow; then
    ready=true
    break
  fi
  sleep 1
done
$ready || { echo "FAILED: the temporary PostgreSQL did not start" >&2; exit 1; }

# PostgreSQL may quote a whole row in its message, so only the part that says
# what failed is shown.
if ! errors=$(docker exec "$drill" pg_restore -U datenaow -d datenaow --exit-on-error \
  /restore/backup/db/db.dump 2>&1); then
  echo "FAILED: pg_restore could not restore the dump (details that may hold data are left out):" >&2
  sed -nE 's/^(pg_restore: error: COPY failed for table "[^"]*").*/\1/; /^pg_restore: error:/p' \
    <<< "$errors" >&2
  exit 1
fi

sql() {
  docker exec "$drill" psql -U datenaow -d datenaow -v ON_ERROR_STOP=1 -Atc "$1"
}

migration=$(sql 'SELECT max(version) FROM _sqlx_migrations HAVING bool_and(success)')
[[ -n $migration ]] || { echo "FAILED: no migration, or an unfinished one" >&2; exit 1; }
echo "latest migration: $migration"
for table in users couples places date_plans; do
  count=$(sql "SELECT count(*) FROM $table")
  echo "$table: $count"
done

# The dump keeps the time it was made.
if [[ -n $(docker exec "$drill" find /restore/backup/db/db.dump -mmin +2880) ]]; then
  echo "WARNING: the newest backup is more than 2 days old: are backups still running?" >&2
fi

# Equal counts could hide a missing file, so every name is looked up. An empty
# file counts as missing. The directory exists only after the first upload.
wanted=$(sql 'SELECT DISTINCT photo_file FROM places WHERE photo_file IS NOT NULL')
found=$(docker exec "$drill" bash -c '
  dir=/restore/backup/uploads/places
  [[ ! -d $dir ]] || find "$dir" -maxdepth 1 -type f -size +0c -printf "%f\n"')
# Number of lines of $1 that are not in $2.
only_in_first() {
  comm -23 <(sort <<< "$1") <(sort <<< "$2") | sed '/^$/d' | wc -l
}
missing=$(only_in_first "$wanted" "$found")
unused=$(only_in_first "$found" "$wanted")
echo "photos in the database: $(sed '/^$/d' <<< "$wanted" | wc -l), missing: $missing"

if [[ $unused -gt 0 ]]; then
  echo "WARNING: $unused photo files are not used by any place" >&2
fi
if [[ $missing -gt 0 ]]; then
  echo "FAILED: $missing photos are missing from the backup. A photo replaced during the" >&2
  echo "backup can cause this: run backup.sh, then this drill again. It must then be clean." >&2
  exit 1
fi
echo "restore drill passed"
