#!/bin/zsh
# Keeps a reverse SSH tunnel from the cloud VM (port 7402 there) to the laptop's server (:7400).
# The VM's front door (tools/cloud/proxy.py) uses the laptop while this is up.
source ~/.oci/bs_env
IP=${1:-$MICRO_IP}
while [ ! -f /Users/devsingh/Developer/battlesnake/work/STOP_RTUNNEL ]; do
  ssh -N -i ~/.ssh/battlesnake_oci -o ServerAliveInterval=5 -o ServerAliveCountMax=2 \
      -o ExitOnForwardFailure=yes -o ConnectTimeout=10 -R 7402:localhost:7400 ubuntu@$IP
  sleep 5
done
