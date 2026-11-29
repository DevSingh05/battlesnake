#!/bin/bash
# On the VM (cron, every 10 min): pick up tune/live.env from the public repo and restart the engine
# when it changed. Only lines of the form SNAKE_NAME=integer are accepted.
URL=https://raw.githubusercontent.com/DevSingh05/battlesnake/main/tune/live.env
T=$(mktemp)
curl -sf -m 20 "$URL" -o "$T" || { rm -f "$T"; exit 0; }
if [ -s "$T" ] && ! grep -qvE '^SNAKE_[A-Z0-9_]+=-?[0-9]+$' "$T" && ! cmp -s "$T" /home/ubuntu/live.env; then
  cp "$T" /home/ubuntu/live.env
  sudo systemctl restart snake-local
  echo "$(date '+%F %T') applied $(tr '\n' ' ' < /home/ubuntu/live.env)" >> /home/ubuntu/apply_live.log
fi
rm -f "$T"
