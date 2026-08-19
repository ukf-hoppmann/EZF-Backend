# Rust verification environment

The standard Rust verification environment is a project-owned, pinned
container image. It extends the local Harness test image with the Rust
toolchain, `cargo-llvm-cov`, native build dependencies, and the Cargo
dependencies required by the current workspace. Python, pytest, and the
Harness container entry point remain supplied by the Harness base image.
Rust 1.88 is pinned because the workspace currently resolves transitive
dependencies whose declared minimum supported Rust version is 1.88.

## Build the image

Building or replacing the image is a non-standard maintenance action because
it downloads operating-system, Python, Rust-tool, and Cargo dependencies. It
must be activated explicitly and is not part of a standard verification run.

From the repository root:

```sh
docker build \
  --tag ezf-backend-rust-test:1.0.0 \
  --file .harness/Containerfile \
  .
```

The repository `.dockerignore` excludes Git metadata, build output, runtime
files, and other non-source artifacts from the build context.

## Standard execution

After the image exists locally, Harness verification remains offline. The image
sets `CARGO_NET_OFFLINE=true`, and the Harness policy declares all standard
runners as network-free and external-service-free. The Harness resolves and
records the actual local image identity for every run.

The Rust adapter:

- executes Cargo without shell interpretation;
- generates Cobertura XML at the Harness-provided coverage path;
- limits the coverage calculation to the configured new source subtree;
- enforces the configured line-coverage threshold;
- emits deterministic JUnit XML at the Harness-provided result path.

Rust verification does not connect to MolgenDB and does not execute migrations,
DDL, or database writes.

## Updating dependencies or tools

Rebuild the image intentionally whenever the pinned Rust base image,
`cargo-llvm-cov`, pytest, or workspace dependencies change. Standard
verification must fail if the required local image or an offline dependency is
missing; it must not download, build, or pull an image implicitly.
