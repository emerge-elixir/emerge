#!/usr/bin/env bash

set -euo pipefail

mode="${1:-all}"
native_cargo_args=()
if [[ "$(uname -s)" == "Darwin" ]]; then
  native_cargo_args=(--no-default-features --features macos)
fi

retry_build() {
  elixir scripts/retry-build.exs "$@"
}

run_quality() {
  mix format --check-formatted
  retry_build mix compile --force --warnings-as-errors
  mix credo --strict
  retry_build cargo clippy --all-targets --manifest-path native/emerge_skia/Cargo.toml "${native_cargo_args[@]}" -- -D warnings
}

run_tests() {
  # Warm build dependencies with retries, but never rerun failed test executions.
  MIX_ENV=test retry_build mix compile --warnings-as-errors
  retry_build cargo test --release --no-run --manifest-path native/emerge_skia/Cargo.toml "${native_cargo_args[@]}"
  retry_build cargo test --release --no-run --manifest-path native/emerge_skia/Cargo.toml "${native_cargo_args[@]}" \
    --features bench-diagnostics --test retained_topology_reads

  if [[ "${CI:-}" == "true" || "${CI:-}" == "1" ]]; then
    mix test --warnings-as-errors
  else
    mix test --include full_sweep --warnings-as-errors
  fi

  cargo test --release --manifest-path native/emerge_skia/Cargo.toml "${native_cargo_args[@]}"
  # This integration target has no tests without diagnostics. Exercise it in CI
  # and local `test`/`all`, not only in manual performance investigations.
  cargo test --release --manifest-path native/emerge_skia/Cargo.toml "${native_cargo_args[@]}" \
    --features bench-diagnostics --test retained_topology_reads
}

run_dialyzer() {
  local output_file
  output_file="$(mktemp)"

  if mix dialyzer >"${output_file}" 2>&1; then
    cat "${output_file}"
    rm -f "${output_file}"
    return 0
  fi

  cat "${output_file}"

  if grep -q "File not found:" "${output_file}"; then
    echo "Detected a stale Dialyzer PLT; rebuilding local PLTs and retrying..." >&2
    rm -f _build/dev/dialyxir_*.plt _build/dev/dialyxir_*.plt.hash
    rm -f "${output_file}"
    mix dialyzer
    return 0
  fi

  rm -f "${output_file}"
  return 1
}

case "$mode" in
  quality)
    run_quality
    ;;
  test)
    run_tests
    ;;
  dialyzer)
    run_dialyzer
    ;;
  all)
    run_quality
    run_tests
    run_dialyzer
    ;;
  *)
    echo "usage: ./ci-tests.sh [quality|test|dialyzer|all]" >&2
    exit 1
    ;;
esac
