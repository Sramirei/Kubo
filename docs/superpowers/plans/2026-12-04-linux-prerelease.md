# Linux installer and prerelease plan

1. Extend build pipeline with Linux portable web stack and pinned DB archives;
   validate paths/ABI/dependencies and include generated catalog, notices.
2. Test packaged installer using fresh roots on Ubuntu22.04/24.04 CI; preserve
   existing unit/native suites and macOS checks. Fix actual failures.
3. Version0.2.0-alpha.1, tester guide, issue template, release notes and strict
   checksum collection. Commit all required source from existing dirty checkout;
   exclude local agent artifacts, generated binaries and secrets.
4. Push branch, wait for real CI, build platform artifacts and review. Publish
   prerelease only after checks/assets pass, with exact tag/commit and downloads.
5. Update VALIDATION with remote run links and limitations, verify downloads.

Review focus: wrong target arch, server programs outside package, ambient Linux
libraries, inherited env/credentials, GLIBC floor, cancellation and child cleanup,
release/tag mismatch, stale artifacts and absence of native coverage.
