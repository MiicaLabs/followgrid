#!/bin/sh
# macOS names an app outside a bundle after its file, in the Dock and in its menu. The binary itself cannot be called
# Followgrid: on a disk that ignores case it would overwrite the `followgrid` command line in the target folder.
binary=$1
shift
if [ "${binary##*/}" = followgrid-desktop ]; then
  named="${binary%/*}/dev-app/Followgrid"
  mkdir -p "${named%/*}" && ln -f "$binary" "$named" && binary=$named
fi
exec "$binary" "$@"
