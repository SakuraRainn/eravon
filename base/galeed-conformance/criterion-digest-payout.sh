#!/bin/sh
# The release digest of the galeed.payout/1 criterion (docs/galeed-payout-v1.md
# §14.5): sha256 over the lines "<sha256 of file>  <name>\n" for the two
# source files of payout-py in this fixed order, followed by the lines
# "<galeed/1 core digest>  galeed/1\n" and "<galeed.roster/1 core digest>
# galeed.roster/1\n" as criterion-digest.sh and criterion-digest-roster.sh
# print them. Run from anywhere; python3 only. The law lines this script reads
# are two holding only a backticked digest each, as §14.4 writes them.
set -e
DIR="$(cd "$(dirname "$0")/payout-py" && pwd)"
CORE=$(sh "$(dirname "$0")/criterion-digest.sh")
ROSTER=$(sh "$(dirname "$0")/criterion-digest-roster.sh")
# the embedded cores must be the ones the law's s14.4 names; any other core
# is another core, and this script prints nothing for it
LAW="$(dirname "$0")/../docs/galeed-payout-v1.md"
if [ ! -f "$LAW" ]; then
  echo "law text $LAW is not beside this script's tree" >&2
  exit 1
fi
if ! grep -q "^\`$CORE\`\$" "$LAW"; then
  echo "core $CORE is not the galeed/1 core named in $LAW s14.4" >&2
  exit 1
fi
if ! grep -q "^\`$ROSTER\`\$" "$LAW"; then
  echo "core $ROSTER is not the galeed.roster/1 core named in $LAW s14.4" >&2
  exit 1
fi
LISTING=""
for f in gpo.py gpolaw.py; do
  H=$(python3 -c "import hashlib,sys; print(hashlib.sha256(open(sys.argv[1],'rb').read()).hexdigest())" "$DIR/$f")
  LISTING="$LISTING$H  $f
"
done
LISTING="$LISTING$CORE  galeed/1
$ROSTER  galeed.roster/1
"
printf '%s' "$LISTING" | python3 -c "import hashlib,sys; print('0x'+hashlib.sha256(sys.stdin.buffer.read()).hexdigest())"
