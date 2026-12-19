# Repository setup: GitHub repo, branch and tag rules, agent skills

## Context

The project aims to build a heavily modified Windows 10 / 11 with an existing image builder,
RustyFiles and other well-suited Windows utilities. Today the folder is not a git repository and
holds only `draft/`, a 457 MB prebuilt reference builder. This plan creates the GitHub repo,
protects `main`, then configures the mattpocock engineering skills.

Decisions made: public repo, GitHub Issues, default triage labels, `CLAUDE.md`.

## 1. Create the repository

- `gh repo create ramyyasser21102/tiny1x-ry21-perfectionism-edition --public --add-readme` with a
  one-line description.
- `--add-readme` lets GitHub create the first commit on `main`. The guard hook forbids local commits
  and pushes to `main`, so nothing is committed or pushed there from this machine.
- Locally: `git init`, add `origin` over SSH, fetch, and create `chore/repository-setup` from
  `origin/main`. GitHub's README arrives with the checkout; `draft/` is untouched.

## 2. Merge settings and rules

Repository settings: merge commits on, squash on, rebase off. Squash commits take the PR title and
body, so they can follow the commit format in the global git rules.

| Ruleset | Applies to | Rules | Bypass |
| --- | --- | --- | --- |
| `main` | default branch | PR required, squash is the only merge method, no force push, no deletion | nobody |
| `version tags` | `v*` tags | no moving, no deletion | nobody |

- Required approvals: 0. GitHub does not let authors approve their own PR, so 1 would lock a solo
  owner out.
- The tag rule is a proposed default, since no tag behavior was specified: a published version
  always points to the same commit.
- Limit: PRs into other branches can use a merge commit, but GitHub still offers squash there.
  Enforcing merge commits needs a "PR required" rule, which would block direct pushes to those
  branches.

Concept to study: GitHub **rulesets**, the layered successor to branch protection.

## 3. Files, on `chore/repository-setup`

| File | Content |
| --- | --- |
| `README.md` | Project goal, the upstream projects with links, branch and merge rules |
| `.gitignore` | `draft/` and `*.iso` |
| `CLAUDE.md` | One-line project description and the block below |
| `docs/agents/issue-tracker.md` | The skill's `issue-tracker-github.md` template, unchanged |
| `docs/agents/triage-labels.md` | The skill's `triage-labels.md` template, unchanged |
| `docs/agents/domain.md` | The skill's `domain.md` template, unchanged |
| `docs/plans/repository-setup.md` | This plan, renamed by topic |

```markdown
## Agent skills

### Issue tracker

Issues and specs live in GitHub Issues, through the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

The five default labels, unchanged. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` and `docs/adr/` at the root. See `docs/agents/domain.md`.
```

Create the missing labels: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`.
GitHub creates `wontfix` by default; check it exists.

## 4. Commit, push, open the PR

Approving this plan authorizes one commit, one push of `chore/repository-setup` and one PR. Files are
staged by name, and the message uses the Problem / Changes / Outcome format. The PR stays open for
you to review and squash-merge.

## Verification

- `gh api repos/{owner}/{repo}/rules/branches/main` lists the PR (squash only), force-push and
  deletion rules.
- `gh api repos/{owner}/{repo}/rulesets/<id>` shows the tag ruleset active on `refs/tags/v*`, with no
  bypass on either ruleset.
- `gh api repos/{owner}/{repo}` shows merge and squash on, rebase off.
- `gh label list` shows all five labels.
- `git status` and `git ls-files` show `draft/` is not tracked.
- `gh pr view` shows the PR open against `main` and mergeable.

No force push to `main` is attempted as a test: the guard forbids it.

## Risks and what is left out

- The reference builder has no license, and its `NOTICE.md` says to confirm permission before public
  redistribution. The repo should link to it, not copy its code or binaries. RustyFiles is MIT.
- Modified Windows images must not be published: Microsoft's terms apply. Publish the build recipe.
- Left out: a license for this repo (your choice, later), CI, enforced branch names, and any
  Windows-building code.
