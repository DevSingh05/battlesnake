#!/bin/zsh
# Exits (waking the session that launched it in the background) when the working tunnel URL
# differs from the one registered on the arena. Costs nothing while waiting.
cd /Users/devsingh/Developer/battlesnake
while true; do
  T=$(cat work/TUNNEL_URL 2>/dev/null); A=$(cat work/ARENA_URL 2>/dev/null)
  if [ -n "$T" ] && [ "$T" != "$A" ] && curl -s -m 8 "$T/" > /dev/null; then echo "tunnel changed: arena=$A new=$T"; exit 0; fi
  sleep 60
done
