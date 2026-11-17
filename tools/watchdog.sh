#!/bin/zsh
# Keeps the live snake server up. Live build = path in work/LIVE_BIN (default variants/v1/snake).
# Logs to work/watchdog.log. Stop: touch work/STOP_WATCHDOG
cd /Users/devsingh/Developer/battlesnake
while [ ! -f work/STOP_WATCHDOG ]; do
  if ! curl -s -m 3 localhost:7400/ > /dev/null; then
    BIN=$(cat work/LIVE_BIN 2>/dev/null || echo variants/v1/snake)
    TAG=$(basename $(dirname $BIN))
    echo "$(date '+%F %T') server down, restarting $BIN" >> work/watchdog.log
    SNAKE_LATENCY_MS=${SNAKE_LATENCY_MS:-220} PORT=7400 SNAKE_LOG_DIR=replays/live/$TAG nohup $BIN >> work/server_$TAG.log 2>&1 &
    sleep 2
  fi
  URL=$(grep -oE 'https://[a-z0-9-]+\.trycloudflare\.com' work/tunnel.log | head -1)
  if [ -n "$URL" ] && ! curl -s -m 8 "$URL/" > /dev/null; then
    echo "$(date '+%F %T') tunnel $URL not answering" >> work/watchdog.log
  fi
  sleep 20
done
