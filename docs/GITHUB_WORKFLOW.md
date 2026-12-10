# Git workflow

Git publishing is separate from editing, validation, and deployment.
Do not create commits, branches, pushes, or pull requests without authorization.

## Before publishing

```sh
git status --short --branch
git diff --check
```

Review only intended files, preserve unrelated changes, and record validation.
Stage explicit paths rather than the entire working tree.

## Publish according to repository rules

If pull requests are required, use an authorized feature branch and open a PR
against `main`. If direct main updates are permitted and explicitly requested,
use a normal non-force push. Local source cannot establish current remote rules.

```sh
git add <REVIEWED_PATHS>
git commit -m "Describe the change"
git push -u origin <BRANCH>
gh pr create --base main --head <BRANCH> --fill
```

Do not force-push or rewrite shared history to bypass rejection. Resolve conflicts
and required checks using the repository's agreed workflow.

See [development validation](DEVELOPMENT.md) and [build/deployment](BUILD.md).
