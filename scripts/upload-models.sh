#!/usr/bin/env bash
# Uploads models/ to the shared Hugging Face repository the apps download from (kasimtmc/plyg-models by default).
#
# Needs the Hugging Face CLI (`pip install -U huggingface_hub`) and a login with write access (`hf auth login`): the
# token stays with the CLI, never in this repository or the apps. Every file is checked against models/SHA256SUMS
# first; the model card is docs/models-README.md.
#
#   scripts/upload-models.sh [owner/name]

set -euo pipefail
cd "$(dirname "$0")/.."
repo="${1:-kasimtmc/plyg-models}"

command -v hf >/dev/null || { echo "the Hugging Face CLI (hf) is missing: pip install -U huggingface_hub" >&2; exit 1; }
hf auth whoami >/dev/null || { echo "not logged in: hf auth login" >&2; exit 1; }

echo "checking models/ against models/SHA256SUMS"
sha256sum --quiet -c models/SHA256SUMS

stage="$(mktemp -d)"
trap 'rm -rf -- "${stage:?}"' EXIT
while read -r _ path; do
    ln -s "$PWD/$path" "$stage/$(basename "$path")"
done < models/SHA256SUMS
sed 's#  models/#  #' models/SHA256SUMS > "$stage/SHA256SUMS"
cp docs/models-README.md "$stage/README.md"

hf repos create "$repo" --type model --exist-ok
hf upload "$repo" "$stage" . --type model --commit-message "Models for plyGround's apps"
echo "uploaded to https://huggingface.co/$repo"
