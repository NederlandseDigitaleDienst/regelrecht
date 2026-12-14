#!/bin/sh
# Run nginx and the site-api side by side, and stop both when either ends.
#
# nginx serves the site and proxies /api/aanmelden to the site-api on
# localhost (packages/site-api). A container with one of the two gone would
# look healthy on /health while the signup form failed, so this script exits
# as soon as either process does, and the platform restarts the container.
# tini (PID 1, with -g) passes a stop signal to all three; the Dockerfile sets
# it to SIGTERM, where the nginx image had SIGQUIT.
set -u

regelrecht-site-api &
api=$!
# Through the image's own entrypoint, so its /docker-entrypoint.d scripts run
# as they did when nginx was the only process.
/docker-entrypoint.sh nginx -g 'daemon off;' &
web=$!

stop() {
  kill -TERM "$api" "$web" 2>/dev/null
  wait
}
trap 'stop; exit 0' TERM INT QUIT

while kill -0 "$api" 2>/dev/null && kill -0 "$web" 2>/dev/null; do
  sleep 2
done

if kill -0 "$api" 2>/dev/null; then
  echo "start-docs: nginx stopped; stopping the site-api" >&2
else
  echo "start-docs: the site-api stopped; stopping nginx" >&2
fi
stop
exit 1
