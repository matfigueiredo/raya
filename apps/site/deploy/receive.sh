#!/bin/sh
# Runs on the VPS when GitHub publishes the site (.github/workflows/deploy-site.yml).
# It is the only thing the deploy key can run (command="..." in authorized_keys): it reads a
# .tar.gz of the site on stdin and replaces the pages and assets, and nothing else.
# /updates/ and /download/ belong to a release and are never touched. Nothing is deleted.
set -eu
umask 022
SITE=${RAYA_SITE_DIR:-/srv/raya-site}
PAGES="privacy.html code-signing.html install.sh index.html" # index.html last: it points to the assets

[ -d "$SITE" ] || { echo "no $SITE here" >&2; exit 1; }
# Beside the site, so that each file enters by a rename, never half written.
new=$(mktemp -d "$SITE-incoming.XXXXXX")
trap 'rm -rf "$new"' EXIT

# At most 50 MB, and only these names.
# shellcheck disable=SC2086
head -c 52428800 | tar -xzf - -C "$new" --no-same-owner --no-same-permissions assets $PAGES

[ -z "$(find "$new" ! -type f ! -type d)" ] || { echo "only plain files are accepted" >&2; exit 1; }
for f in $PAGES assets/site.css assets/site.js; do
  [ -s "$new/$f" ] || { echo "$f is missing or empty" >&2; exit 1; }
done
find "$new" -type d -exec chmod 755 {} +
find "$new" -type f -exec chmod 644 {} +

(cd "$new" && find assets -type d) | while IFS= read -r d; do mkdir -p "$SITE/$d"; done
(cd "$new" && find assets -type f) | while IFS= read -r f; do mv -f "$new/$f" "$SITE/$f"; done
for f in $PAGES; do mv -f "$new/$f" "$SITE/$f"; done
echo "site published"
