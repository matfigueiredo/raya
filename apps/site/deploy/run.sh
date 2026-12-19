#!/bin/sh
# Serves the landing page from /srv/raya-site on the VPS, behind the Traefik that Dokploy runs.
# Usage on the VPS: sh run.sh <host> [<host> ...]
#   e.g. sh run.sh raya.<SERVER-IP>.traefik.me       (temporary, HTTP)
#        sh run.sh useraya.io www.useraya.io            (real domain, HTTPS via Let's Encrypt)
set -eu
[ $# -ge 1 ] || { echo "usage: $0 <host> [<host> ...]"; exit 1; }

rule=""
for h in "$@"; do
  part="Host(\`$h\`)"
  rule="${rule:+$rule || }$part"
done

case "$1" in
  *.traefik.me) https=false ;;
  *) https=true ;;
esac

docker rm -f raya-site >/dev/null 2>&1 || true

set -- \
  -l traefik.enable=true \
  -l "traefik.http.routers.raya-site-web.rule=$rule" \
  -l traefik.http.routers.raya-site-web.entrypoints=web \
  -l traefik.http.services.raya-site.loadbalancer.server.port=80

if [ "$https" = true ]; then
  set -- "$@" \
    -l "traefik.http.routers.raya-site-web.middlewares=redirect-to-https@file" \
    -l "traefik.http.routers.raya-site.rule=$rule" \
    -l traefik.http.routers.raya-site.entrypoints=websecure \
    -l traefik.http.routers.raya-site.tls.certresolver=letsencrypt
fi

conf=""
[ -f /srv/raya-site.conf ] && conf="-v /srv/raya-site.conf:/etc/nginx/conf.d/default.conf:ro"

# shellcheck disable=SC2086
docker run -d --name raya-site --restart unless-stopped \
  --network dokploy-network \
  -v /srv/raya-site:/usr/share/nginx/html:ro $conf \
  "$@" \
  nginx:1.27-alpine
