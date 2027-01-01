#!/usr/bin/env bash
# Encrypted off-site backup of the database and the place photos (P80).
set -euo pipefail
umask 077
cd "$(dirname "$0")"

uploads="${COMPOSE_PROJECT_NAME:-datenaow-prod}_uploads"
# `docker run -v` would silently create a missing volume and back up nothing.
docker volume inspect "$uploads" > /dev/null

work=$(mktemp -d)
# A second Ctrl-C must not interrupt the cleanup.
trap 'trap "" HUP INT TERM; rm -rf "$work"' EXIT
# With a trap of its own, a signal waits for the running command: cleaning up
# earlier would leave a container behind that still works on the data.
trap 'exit 1' HUP INT TERM

# The exit code of pg_dump is the check that matters; whether the dump can
# really be restored is proved by restore-drill.sh only.
docker compose exec -T postgres pg_dump -U datenaow -d datenaow -Fc > "$work/db.dump"
[[ -s $work/db.dump ]] || { echo "pg_dump wrote an empty file" >&2; exit 1; }

# Tests only: a local repository directory, mounted at the same path.
extra=()
if [[ -n ${RESTIC_LOCAL_REPO:-} ]]; then
  extra=(-v "$RESTIC_LOCAL_REPO:$RESTIC_LOCAL_REPO")
fi

restic() {
  docker run --rm --env-file "${BACKUP_ENV_FILE:-.env.backup}" --hostname datenaow \
    "${extra[@]}" \
    -v "$work:/backup/db:ro" \
    -v "$uploads:/backup/uploads:ro" \
    -v datenaow-restic-cache:/root/.cache/restic \
    restic/restic:0.20.0 "$@"
}

# A crash leaves a lock behind that would block every later prune. This removes
# only stale locks (not refreshed for 30 minutes), never one in use. A
# failure is no reason to skip the backup; the steps below report real problems.
restic unlock || echo "WARNING: could not remove stale locks" >&2
# --retry-lock: deploy.sh and the timer may run a backup at the same time.
restic backup /backup --tag datenaow --retry-lock 10m
# Deleted data must be gone from the backups after at most 30 days
# (docs/DECISIONS.md #81): 21 days here, the rest is B2's hidden-file rule.
restic forget --tag datenaow --group-by host,tags --keep-within 21d --prune --max-unused 0 \
  --retry-lock 10m
echo "backup finished"

# The backup is done: a failed ping is a warning, not a failed backup.
if [[ -n ${BACKUP_PING_URL:-} ]]; then
  curl --fail --silent --show-error --max-time 10 "$BACKUP_PING_URL" > /dev/null \
    || echo "WARNING: could not reach BACKUP_PING_URL" >&2
fi
