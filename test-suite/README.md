# LLM Mesh test suite

This directory is reserved for cross-component integration, deployment E2E, and performance tests.
Those suites have not been implemented yet.

Current checks live with the component they validate:

- Gateway unit and integration tests: [`llm-mesh-gateway/tests`](../llm-mesh-gateway/tests)
- Python SDK tests: [`llm-mesh-sdk/python/tests`](../llm-mesh-sdk/python/tests)
- TypeScript typecheck and production build: the
  [TypeScript workflow](../.github/workflows/typescript-build.yml)
- Docker, Helm, and migration validation: the
  [deployment workflow](../.github/workflows/deployment-build.yml)

The repository-root [local testing guide](../README.md#local-testing) provides the current manual
gateway smoke test.
