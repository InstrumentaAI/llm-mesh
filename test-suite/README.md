# test-suite

Comprehensive integration, end-to-end, and performance tests for llm-mesh.

## Overview

Contains all tests that verify the gateway and SDK working together, with real or mocked provider integrations.

## Structure

```
test-suite/
├── integration/        # Integration tests (providers, caching, rate limiting)
├── e2e/                # End-to-end tests (full flows)
├── performance/        # Performance and load tests
├── conftest.py         # Shared pytest fixtures
└── docker-compose.test.yml  # Test environment
```

## Running Tests

(Coming soon)
