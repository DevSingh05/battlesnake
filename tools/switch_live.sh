#!/bin/zsh
# Safely switch the live build: tools/switch_live.sh variants/vN/snake
# Waits until (a) every game logged in the last 15 min has an "end" row and (b) no request
# for 45 s, then swaps work/LIVE_BIN and kills the old server (watchdog restarts the new one
# within ~20 s). The matchmaker starts a batch about every 14 min, so the idle window is long.
cd /Users/devsingh/Developer/battlesnake
NEW=$1; [ -x "$NEW" ] || { echo "not executable: $NEW"; exit 1; }
while true; do
  busy=0
  for f in $(find replays/live -name '*.jsonl' -mmin -15); do
    grep -q '"kind":"end"' $f || busy=1
  done
  last=$(find replays/live -name '*.jsonl' -newermt "-45 seconds" | wc -l)
  [ $busy -eq 0 ] && [ $last -eq 0 ] && break
  sleep 5
done
OLD=$(cat work/LIVE_BIN)
echo $NEW > work/LIVE_BIN
pkill -f "$(dirname $OLD)/snake" 
echo "$(date '+%F %T') switch $OLD -> $NEW" >> work/watchdog.log
for i in {1..30}; do curl -s -m 2 localhost:7400/ > /dev/null && { echo "up on $NEW after ${i}s"; exit 0; }; sleep 1; done
echo "NOT UP after 30 s"; exit 1
