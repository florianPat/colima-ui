#!/bin/bash
# Usage: fetch-vm-bundle.sh [local krun-lab-*.tar.gz]
# Puts the VM package pinned in vm-bundle.env into the app's resources, from its vmm-lab release or a local copy.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
source "$here/vm-bundle.env"
dir=$here/../src-tauri/resources/stack
file=$dir/$name.tar.gz
verify() { echo "$sha256  $1" | shasum -a 256 -c - >/dev/null 2>&1; }

if [[ ! -e $file ]] || ! verify "$file"; then
  mkdir -p "$dir"
  if (($#)); then
    cp "$1" "$file.part"
  else
    curl -fL --retry 3 -o "$file.part" "https://github.com/florianPat/vmm-lab/releases/download/$name/$name.tar.gz"
  fi
  verify "$file.part" || {
    rm -f "$file.part"
    echo "error: the package is not the $name pinned in scripts/vm-bundle.env (sha256 differs)" >&2
    exit 1
  }
  mv "$file.part" "$file"
fi
find "$dir" -type f ! -name "$name.tar.gz" -delete
echo "VM package $name is in place"
