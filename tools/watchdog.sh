#!/bin/zsh
# Keeps the live snake server and the Cloudflare quick tunnel up.
# Live build = path in work/LIVE_BIN. Logs to work/watchdog.log. Stop: touch work/STOP_WATCHDOG
# Tunnel: if the URL fails 6 checks in a row (~3 min), cloudflared is restarted. The new URL goes to
# work/TUNNEL_URL; the URL registered on the arena is work/ARENA_URL. When they differ, the arena
# snake URL must be updated (tools/wait_tunnel_change.sh wakes the main session for that).
cd /Users/devsingh/Developer/battlesnake
fails=0
while [ ! -f work/STOP_WATCHDOG ]; do
  if ! curl -s -m 3 localhost:7400/ > /dev/null; then
    BIN=$(cat work/LIVE_BIN 2>/dev/null || echo variants/v1/snake)
    TAG=$(basename $(dirname $BIN))
    echo "$(date '+%F %T') server down, restarting $BIN" >> work/watchdog.log
    SNAKE_LATENCY_MS=${SNAKE_LATENCY_MS:-220} PORT=7400 SNAKE_LOG_DIR=replays/live/$TAG nohup $BIN >> work/server_$TAG.log 2>&1 &
    sleep 2
  fi
  URL=$(grep -oE 'https://[a-z0-9-]+\.trycloudflare\.com' work/tunnel.log 2>/dev/null | grep -v '//api\.' | head -1)
  if [ -n "$URL" ] && curl -sf -m 8 "$URL/" > /dev/null; then
    fails=0; [ "$(cat work/TUNNEL_URL 2>/dev/null)" = "$URL" ] || echo $URL > work/TUNNEL_URL
  else
    fails=$((fails+1))
    echo "$(date '+%F %T') tunnel ${URL:-none} not answering ($fails)" >> work/watchdog.log
    if [ $fails -ge 6 ] || ! pgrep -f "cloudflared tunnel" > /dev/null; then
      echo "$(date '+%F %T') restarting cloudflared" >> work/watchdog.log
      pkill -f "cloudflared tunnel"; sleep 2
      mv work/tunnel.log work/tunnel_$(date +%m%d%H%M).log 2>/dev/null
      nohup cloudflared tunnel --no-autoupdate --url http://localhost:7400 > work/tunnel.log 2>&1 &
      fails=0; sleep 15
    fi
  fi
  sleep 20
done
