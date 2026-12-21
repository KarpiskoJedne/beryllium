# Beryllium Minecraft Server — Makefile
#
# Common development tasks.
#
#   make help           Show available targets
#   make check          Run cargo check
#   make clippy         Run clippy (deny warnings)
#   make test           Run the test suite
#   make fmt            Format code
#   make fmt-check      Check formatting
#   make build          Build release binary
#   run                 Run the server (dev)
#   make docker-build   Build the Docker image
#   make docker-run     Run via Docker Compose
#   make clean          Clean build artifacts

.PHONY: help check clippy test fmt fmt-check build run docker-build docker-run clean

CARGO ?= cargo
DOCKER_COMPOSE ?= docker compose

help: ## Show this help message
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "\033[36m%-20s\033[0m %s\n", $$1, $$2}'

check: ## Run cargo check --workspace
	$(CARGO) check --workspace

clippy: ## Run clippy with -D warnings
	$(CARGO) clippy --workspace --all-targets -- -D warnings

test: ## Run the test suite
	$(CARGO) test --workspace

fmt: ## Format all Rust code
	$(CARGO) fmt --all

fmt-check: ## Check formatting without applying
	$(CARGO) fmt --all -- --check

build: ## Build release binary
	$(CARGO) build --release --bin beryllium

run: ## Run the server in development
	$(CARGO) run --bin beryllium

docker-build: ## Build the Docker image
	docker build -t karpiskojedne/beryllium:latest .

docker-run: ## Run via Docker Compose
	$(DOCKER_COMPOSE) up -d

clean: ## Clean build artifacts
	$(CARGO) clean
	rm -rf target/

verify: fmt-check clippy test check ## Run full verification pipeline (CI-equivalent)
