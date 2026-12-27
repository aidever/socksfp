.PHONY: all web node ebpf test demo check
all: node
web: web/node_modules/.installed
	cd web && npm run build

web/node_modules/.installed: web/package.json web/package-lock.json
	cd web && npm ci --no-audit --no-fund
	touch $@

node: web
	cargo build --locked --release

ebpf: web
	cargo build --locked --release --features ebpf

demo: web
	cargo run --locked -- demo

test: web
	cargo test --locked --workspace
	cargo build --locked
	bash tests/browser.sh
	python3 tests/node.py
	node web/tests/first-run.mjs
	bash tests/install.sh

check:
	cargo fmt --all --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
