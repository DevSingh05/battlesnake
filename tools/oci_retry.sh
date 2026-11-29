#!/bin/zsh
# Retry creating the Always Free ARM instance (VM.Standard.A1.Flex; 4 OCPU / 24 GB, then 2 / 12,
# then 1 / 6 in each AD) until capacity
# is available. IDs come from ~/.oci/bs_env (T, SUB, IMG). Exits 0 once an instance exists and
# writes its OCID to work/OCI_INSTANCE. Log: work/oci_retry.log. Stop: touch work/STOP_OCI_RETRY.
cd /Users/devsingh/Developer/battlesnake
source ~/.oci/bs_env
export SUPPRESS_LABEL_WARNING=True
O=~/.oci/venv/bin/oci
n=0
while [ ! -f work/STOP_OCI_RETRY ]; do
  for AD in Aptm:US-ASHBURN-AD-1 Aptm:US-ASHBURN-AD-2 Aptm:US-ASHBURN-AD-3; do
   for SZ in "4 24" "2 12" "1 6"; do
    CPU=${SZ% *}; MEM=${SZ#* }
    n=$((n+1))
    OUT=$($O compute instance launch --no-retry -c $T --availability-domain $AD --shape VM.Standard.A1.Flex \
      --shape-config "{\"ocpus\":$CPU,\"memoryInGBs\":$MEM}" --image-id $IMG --subnet-id $SUB \
      --assign-public-ip true --display-name battlesnake --boot-volume-size-in-gbs 50 \
      --ssh-authorized-keys-file ~/.ssh/battlesnake_oci.pub 2>&1)
    ID=$(echo "$OUT" | grep -oE '"id": "ocid1\.instance[^"]+' | head -1 | cut -d'"' -f4)
    if [ -n "$ID" ]; then
      echo "$(date '+%F %T') try $n $AD $CPU/$MEM CREATED $ID" >> work/oci_retry.log
      echo $ID > work/OCI_INSTANCE
      exit 0
    fi
    MSG=$(echo "$OUT" | grep -oE '"message": "[^"]+' | head -1 | cut -c13-90)
    echo "$(date '+%F %T') try $n $AD $CPU/$MEM ${MSG:-$(echo $OUT | head -c 120)}" >> work/oci_retry.log
    case "$MSG" in *"Too many"*) sleep 300;; esac
    sleep 35
   done
  done
done
