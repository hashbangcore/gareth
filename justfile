mod dist

default: check

release:
    just  release-info
    just  release-build

release-info:
    just dist::info

release-build:
    just dist::tag
    just dist::build
    just dist::artifacts
    just dist::checksum
    just dist::upload

commit hint="" *files="":
    gareth script commit -- -p {{ quote(hint) }} {{ files }}

install:
    cargo install --path . --bin gareth
    cd ~/work/environment/dotfiles/source/completions && gareth completion bash > gareth && just

dump:
    find src -type f -exec sh -c 'for f; do echo "--- $f ---"; cat "$f"; done' sh {} + | larry "tree -I 'docs|target|result'" 

watch task="check":
    cargo watch -c -w src -x {{ task }}

check:
    cargo check
    cargo test
    cargo clippy
