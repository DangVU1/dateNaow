#!/usr/bin/env bash
# Deploys the checked-out commit (P77-P79):
#   git fetch origin && git checkout --detach <commit> && ./deploy/deploy.sh
# Pass --with-migrations when it asks for it.
set -euo pipefail
# A failed query inside $(...) must stop the script, never look like an empty
# database: that would skip the backup.
shopt -s inherit_errexit
cd "$(dirname "$0")"
export LC_ALL=C

confirmed=${1:-}
if [[ $# -gt 1 || ( -n $confirmed && $confirmed != --with-migrations ) ]]; then
  echo "usage: deploy.sh [--with-migrations]" >&2
  exit 2
fi
changes=$(git status --porcelain)
[[ -z $changes ]] || { echo "the checkout has local changes" >&2; exit 2; }
grep -q '^IMAGE_TAG=' .env || { echo "deploy/.env has no IMAGE_TAG= line" >&2; exit 2; }
tag=$(git rev-parse HEAD)
last_good=$(cat .last-good 2> /dev/null || true)
current=$(sed -n 's/^IMAGE_TAG=//p' .env)
stay=${current:+ To stay on the current version: git checkout --detach $current}
# For this script's own compose calls; written to .env right before `up`.
export IMAGE_TAG=$tag

sql() {
  docker compose exec -T postgres psql -U datenaow -d datenaow -v ON_ERROR_STOP=1 -Atc "$1"
}
# Migration versions a commit ships, and those the database has.
shipped() {
  git -C .. ls-tree --name-only "$1" backend/migrations/ | sed -E 's#.*/([0-9]+)_.*#\1#' | sort
}
applied() {
  local exists
  exists=$(sql "SELECT to_regclass('_sqlx_migrations') IS NOT NULL")
  case $exists in
    t) sql 'SELECT version FROM _sqlx_migrations' | sort ;;
    f) ;;
    *) echo "unexpected answer from the database: $exists" >&2; return 1 ;;
  esac
}
rollback_hint() {
  local now
  if [[ -z $last_good ]]; then
    echo "There is no earlier good version."
  elif [[ $last_good == "$tag" ]]; then
    echo "This commit is itself the last good version: check .env and the logs."
  elif ! now=$(applied); then
    echo "Could not read the migrations: check the database before any rollback."
  elif [[ -z $(comm -13 <(shipped "$last_good") <(echo "$now") | sed '/^$/d') ]]; then
    echo "Rollback possible: git checkout --detach $last_good && ./deploy/deploy.sh"
  else
    echo "NO rollback to $last_good: the database has newer migrations. Fix forward (docs/deployment.md)."
  fi
}

if [[ -z ${SKIP_PULL:-} ]]; then # set in local tests only
  docker compose pull
fi
# --no-recreate: a commit that changes the database service must not restart it
# before the checks and the backup below.
docker compose up -d --wait --no-recreate postgres

before=$(applied)
if [[ -z $before && -n $last_good ]]; then
  echo "REFUSED: $last_good was deployed here, but the database is empty. Check the" >&2
  echo "project name and the volume. After a deliberate reset, delete deploy/.last-good." >&2
  exit 3
fi
unknown=$(comm -13 <(shipped "$tag") <(echo "$before") | sed '/^$/d')
if [[ -n $unknown ]]; then
  echo "REFUSED: the database has migrations this commit does not know; it would not start:" >&2
  echo "$unknown" >&2
  echo "Nothing was changed.$stay" >&2
  exit 3
fi
if [[ -n $before ]]; then
  new=$(comm -23 <(shipped "$tag") <(echo "$before"))
  if [[ -n $new && $confirmed != --with-migrations ]]; then
    echo "This commit adds migrations. Afterwards the running version cannot be restored:" >&2
    echo "$new" >&2
    echo "Nothing was changed.$stay" >&2
    echo "To go on, run again with --with-migrations." >&2
    exit 4
  fi
  ./backup.sh
fi

# So that every later `docker compose ...` typed by hand works.
sed -i "s/^IMAGE_TAG=.*/IMAGE_TAG=$tag/" .env
grep -qx "IMAGE_TAG=$tag" .env

if ! docker compose up -d --wait --wait-timeout 180; then
  docker compose logs --no-color --tail 50 backend >&2 || true
  echo "FAILED to start $tag." >&2
  rollback_hint >&2
  exit 1
fi

if ! base_url=$(docker compose exec -T backend printenv APP_BASE_URL); then
  echo "The backend stopped right after starting. $tag is NOT recorded as good." >&2
  rollback_hint >&2
  exit 1
fi
if ! curl --fail --silent --show-error --max-time 10 \
  --retry 20 --retry-delay 6 --retry-all-errors \
  "$base_url/api/v1/health"; then
  echo "The containers run, but $base_url does not answer: check DNS, the firewall and" >&2
  echo "the certificate (docker compose logs web). $tag is NOT recorded as good." >&2
  rollback_hint >&2
  exit 1
fi
echo

echo "$tag" > .last-good
echo "deployed $tag (previous good version: ${last_good:-none})"
