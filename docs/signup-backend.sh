#!/bin/sh
# Point /api/aanmelden at the editor of this deployment.
#
# The signup form posts to /api/aanmelden on the docs host; nginx proxies it
# to the editor-api, which holds the chat webhook (see
# packages/editor-api/src/signup.rs). Which editor depends on the deployment
# this pod belongs to, and only the pod's HOSTNAME says that reliably: it has
# the shape {deployment}-{component}-{rs}-{pod}, and ZAD's clone-from cannot
# copy it from production into a preview. editor-api reads it the same way to
# find pipelineapi (regelrecht_corpus::deployment_from_hostname), and this
# follows the same rule: "regelrecht" or "pr<digits>", at least three dashes.
#
# The editor is addressed by its in-cluster service name, resolved per
# request through the pod's own nameserver. nginx's resolver does not apply
# the search domains in resolv.conf, so the name is completed with the first
# of them, the pod's namespace. Resolving per request also means a deployment
# without an editor (a preview of the docs alone) still starts; the form then
# gets a 502.
#
# SIGNUP_BACKEND_URL overrides the target outside the cluster, where the
# hostname has no such shape. Without either, the form gets a 503.
#
# Runs from /docker-entrypoint.d before nginx starts, and writes the file that
# docs/nginx.conf includes in the location.
set -eu

out=/etc/nginx/signup-backend.conf

deployment=""
case "${HOSTNAME:-}" in
  *-*-*-*)
    first=${HOSTNAME%%-*}
    case "$first" in
      regelrecht) deployment=$first ;;
      pr*)
        digits=${first#pr}
        case "$digits" in
          '' | *[!0-9]*) ;;
          *) deployment=$first ;;
        esac
        ;;
    esac
    ;;
esac

nameserver=$(awk '$1 == "nameserver" { print $2; exit }' /etc/resolv.conf 2>/dev/null || true)
search=$(awk '$1 == "search" { print $2; exit }' /etc/resolv.conf 2>/dev/null || true)
case "$nameserver" in
  *:*) nameserver="[$nameserver]" ;;
esac

backend=""
if [ -n "$deployment" ] && [ -n "$search" ]; then
  backend="http://${deployment}-editor.${search}:8000"
elif [ -n "${SIGNUP_BACKEND_URL:-}" ]; then
  # The value lands in nginx config: only a plain http(s) URL, nothing that
  # could end the directive or add another.
  case "$SIGNUP_BACKEND_URL" in
    *[!]A-Za-z0-9.:/_[-]*) echo "signup-backend: SIGNUP_BACKEND_URL has characters a URL here may not; ignored" ;;
    http://* | https://*) backend=$SIGNUP_BACKEND_URL ;;
    *) echo "signup-backend: SIGNUP_BACKEND_URL is not an http(s) URL; ignored" ;;
  esac
fi

if [ -n "$backend" ] && [ -n "$nameserver" ]; then
  echo "signup-backend: /api/aanmelden goes to $backend"
  {
    echo "resolver $nameserver valid=30s;"
    echo "set \$signup_backend $backend;"
  } > "$out"
else
  echo "signup-backend: no editor to send /api/aanmelden to; it answers 503"
  echo 'set $signup_backend "";' > "$out"
fi
