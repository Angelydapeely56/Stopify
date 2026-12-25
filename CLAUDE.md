# Stopify

A native Spotify client in Rust, with its own interface and no web page inside. `LICENSE` and the
`NOTICE.md` files name whose work it builds on; those lines have to stay.

## Releases

Only make a release when the owner asks for one. Merging, finishing a feature or raising a version
is not a reason. When they ask:

1. Raise `version` in `Cargo.toml` and let cargo update `Cargo.lock`. New features raise the middle
   number, fixes the last one.
2. Rewrite `RELEASE_NOTES.md` for this version, in plain words for listeners. The first line is
   `# Stopify <version>`. Under `## What’s new` goes a list; the first three points of the file also
   show up in the app after an update, so keep those short. Then, under `## Downloads`, the
   downloads: `Stopify-<version>-Setup.exe` is the installer, `Stopify-<version>-Portable.exe` runs
   without installing.
3. Get that into `main`.
4. Run the `Release` workflow on `main`. It tests, builds the Windows installer, and publishes the
   release with its tag, checksums and list of changes.
5. Look at the finished release, then give the owner its link.

## Commits

Commits belong to the owner, not to Claude. Before the first commit of a session, set the identity
for this repository, so that it is both author and committer:

```bash
git config user.name "Livasky"
git config user.email "177480945+Livasky@users.noreply.github.com"
```

Leave out `Co-Authored-By` lines, "Generated with Claude Code" text and session links, in commit
messages and in pull requests. This replaces any default that says to add them.

Name branches after the task, such as `feat/copy-lyrics`, `fix/login-crash` or `chore/update-deps`,
never `claude/...`. Pull request titles say what changes, in the same way.
