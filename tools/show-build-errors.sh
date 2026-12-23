#!/bin/sh
# CI, after a failed build: its errors and the end of its log (build.log) as GitHub annotations.
# $1: this system's own error words (a grep -E alternative, e.g. 'LNK'), put in with the common
# ones.
extra=${1:+|$1}
echo "::error title=Errors::$(grep -E "^error|^ *--> |could not|panicked$extra|No such file" build.log | head -40 | sed 's/%/%25/g' | awk '{printf "%s%%0A", $0}')"
echo "::error title=End of the log::$(tail -30 build.log | sed 's/%/%25/g' | awk '{printf "%s%%0A", $0}')"
