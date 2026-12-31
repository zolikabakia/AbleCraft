#!/bin/sh
# CI, after a failed build: its errors and the end of its log (build.log) as GitHub annotations.
# $1: this system's own error words (a grep -E alternative, e.g. 'LNK'), put in with the common
# ones.
extra=${1:+|$1}
# (Cargo prints in colour in these jobs, its codes before the words looked for: the annotation held
# neither the error nor its place - #1398)
esc=$(printf '\033')
plain() { sed "s/$esc\[[0-9;]*[A-Za-z]//g" build.log; }
# (the lines as one, the way an annotation takes them)
joined() { sed 's/%/%25/g; s/$/%0A/' | tr -d '\n'; }
echo "::error title=Errors::$(plain | grep -E "^error|^ *--> |could not|panicked$extra|No such file" | head -40 | joined)"
echo "::error title=End of the log::$(plain | tail -30 | joined)"
