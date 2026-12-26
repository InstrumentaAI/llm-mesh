# LLM Mesh documentation

These documents describe the behavior of the code in the branch or tag currently being viewed.

## Start here

- [Architecture](./architecture.md) — components, storage, configuration, and request flow
- [API reference](./api-reference.md) — gateway endpoints, authentication, fallbacks, limits, and errors
- [Deployment guide](./deployment.md) — build images, apply migrations, and install the Helm charts
- [Local prerequisites](./local-prerequisites.md) — Docker, local tooling, and Keycloak setup
- [Windows WSL2 setup](./windows-wsl-setup.md) — supported Windows development environment
- [Documentation versioning](./documentation-versioning.md) — branch and release documentation policy

## Component documentation

- [Gateway](../llm-mesh-gateway/README.md)
- [Control plane](../llm-mesh-control-plane/README.md)
- [Python SDK](../llm-mesh-sdk/python/README.md)
- [PostgreSQL migrations](../database/postgres/README.md)
- [Local testing](../README.md#local-testing)

## Design records

The [RFC directory](./rfc/README.md) records architectural proposals and the reasoning behind
them. RFCs are not the live product contract. When an RFC and current documentation disagree, the
current documentation and implementation take precedence.

## Reading another version

Documentation lives with the code. Use GitHub's branch selector to choose `main`, a supported
`release/*` branch, or a version tag. Repository-relative links continue within the selected
version.
