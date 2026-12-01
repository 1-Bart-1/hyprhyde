BINARY := hyprhyde
UNIT_DIR := $(HOME)/.config/systemd/user

.PHONY: build install clean test e2e

build:
	cargo build --release --locked

install: build
	install -Dm755 target/release/$(BINARY) $(HOME)/.local/bin/$(BINARY)
	mkdir -p $(UNIT_DIR)
	sed 's|/usr/bin/|%h/.local/bin/|' $(BINARY).service > $(UNIT_DIR)/$(BINARY).service

clean:
	cargo clean

test:
	cargo test --locked

e2e:
	sh tests/e2e/run.sh
