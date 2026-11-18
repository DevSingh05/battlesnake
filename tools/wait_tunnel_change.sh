#!/bin/zsh
# Exits (waking the session that launched it in the background) when something needs a browser fix:
#  - the working tunnel URL differs from the one registered on the arena (work/ARENA_URL), or
#  - no real ladder game (opponent not "Opponent N") has been logged for 45 min -> arena may have auto-paused
#    the snake (Resume Matchmaking on the profile page).
# Costs nothing while waiting.
cd /Users/devsingh/Developer/battlesnake
while true; do
  T=$(cat work/TUNNEL_URL 2>/dev/null); A=$(cat work/ARENA_URL 2>/dev/null)
  if [ -n "$T" ] && [ "$T" != "$A" ] && curl -s -m 8 "$T/" > /dev/null; then echo "tunnel changed: arena=$A new=$T"; exit 0; fi
  REAL=$(find replays/live -name '*.jsonl' -mmin -45 -exec grep -L '"name":"Opponent [0-9]' {} + 2>/dev/null | head -1)
  if [ -z "$REAL" ] && [ $(( $(date +%s) - $(stat -f %m work/ARENA_URL) )) -gt 2700 ]; then echo "no real games for 45 min"; exit 0; fi
  sleep 60
done
