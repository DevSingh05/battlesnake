#!/bin/zsh
# Run a build on a spare port WITHOUT touching the live server.
#   tools/test_server.sh variants/vN/snake 7403   -> prints the PID; stop it with: kill <PID>
# Copies the launcher's binary to work/test_bins/ first, so `pkill -f variants/...` style cleanup
# can never match (and kill) the live server process. NEVER pkill by a variants/ path.
cd /Users/devsingh/Developer/battlesnake
L=$1; PORT=${2:-7403}
mkdir -p work/test_bins
T=work/test_bins/$(basename $(dirname $L))_$PORT
cp "$(dirname $L)/snake.bin" "$T.bin"
sed "s|exec \"\$(dirname \$0)/snake.bin\"|exec $PWD/$T.bin|" "$L" > "$T.sh"; chmod +x "$T.sh"
PORT=$PORT "$T.sh" > "$T.log" 2>&1 &
echo $!
