ifeq ($(OS),Windows_NT)
    DETECTED_OS := Windows
    ifneq ($(wildcard C:/Program Files/Git/usr/bin/sh.exe),)
        SHELL := C:/Program Files/Git/usr/bin/sh.exe
    endif
    RM := rm -rf
    MKDIR := mkdir -p
else
    DETECTED_OS := $(shell uname -s)
    RM := rm -rf
    MKDIR := mkdir -p
endif

CARGO ?= cargo
TARGET_DIR := target
PACKAGE_CORE := metaclean-core
PACKAGE_APP := metaclean-app

.PHONY: all clean build build-release test fmt clippy check cross

all: build

clean:
	$(RM) $(TARGET_DIR)

build:
	$(CARGO) build --workspace

build-release:
	$(CARGO) build --workspace --release

test:
	$(CARGO) test --workspace

fmt:
	$(CARGO) fmt --all

clippy:
	$(CARGO) clippy --workspace --all-targets -- -D warnings

check: fmt clippy test
