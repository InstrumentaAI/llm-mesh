# Documentation versioning

LLM Mesh documentation is stored beside the code it describes. GitHub's branch selector therefore
acts as the documentation version selector: changing branches changes the README and every
repository-relative document together.

## Branches and tags

| Reference | Purpose | Documentation expectation |
| --- | --- | --- |
| `main` | Current development | Documents behavior present on `main` |
| `release/1.x` | Maintained V1 line | Documents the latest supported V1 behavior |
| `feature/<name>` | Temporary feature work | Updates documentation in the same PR as behavior |
| `fix/<name>` | Temporary corrective work | Updates affected documentation in the same PR |
| `docs/<name>` | Documentation-only work | Contains no product behavior changes |
| `v1.0.0` | Immutable release | Exact documentation shipped with that release |

Feature branches are previews, not stable user documentation. Direct users to a `release/*`
branch or version tag.

## Documentation rules

1. Update documentation in the same pull request as a behavior or configuration change.
2. Use repository-relative links, such as `../llm-mesh-gateway/README.md`.
3. Do not use internal links containing `/blob/main/`, `/tree/main/`, or a commit SHA.
4. Describe current behavior in regular documentation and design reasoning in an RFC.
5. Never change an old RFC to make it look like the implementation was always different. Add a
   new decision or update current documentation instead.
6. Apply a documentation fix to the oldest supported release it affects, then carry it forward to
   newer release branches and `main`.
7. Treat a version tag as immutable. Correct a released document through a new patch release.

## Release workflow

```text
feature or fix branch
        |
        | reviewed pull request with documentation
        v
      main
        |
        | controlled release pull request
        v
  release/1.x
        |
        | protected version tag
        v
     v1.0.0
```

When preparing a release:

1. Create or update the matching `release/<major>.x` branch from reviewed code.
2. Confirm the root README and component documentation describe that branch.
3. Run all required CI checks.
4. Create the immutable semantic-version tag from the protected release branch.

## GitHub protection

Protect `main` and `release/*` with GitHub rulesets that require pull requests, review, resolved
conversations, and passing CI. Block force pushes and deletions. Protect `v*` tags so only
maintainers or release automation can create them and nobody can update or delete them.

Temporary feature branches normally remain unprotected. Their changes cannot enter a protected
branch without satisfying the destination branch's rules.

Some repository workflows use path filters. Do not make a path-filtered check universally required
until it has been changed to report a result for every pull request; otherwise unrelated pull
requests can remain blocked waiting for a check that never started.

## Pull-request checklist

Before merging a behavior change, verify:

- the root or relevant component README remains accurate;
- the API reference reflects request, response, and error changes;
- the deployment guide reflects environment, Secret, image, migration, or Helm changes;
- all internal links are relative and resolve within the branch;
- an RFC is added when the change introduces a significant architectural decision.
