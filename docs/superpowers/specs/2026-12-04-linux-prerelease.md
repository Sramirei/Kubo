# Linux installer and public testing release

Authorized: extend the existing first-run installer to Linux and publish a version,
release and downloads so people can help test. Preserve the dirty implementation.

Scope: Linux x86_64 glibc Ubuntu22.04/24.04, macOS ARM15+. Same Tauri/Rust/React,
private components/services and supervised processes. Linux includes verified
Apache/PHP, MySQL8.4.13 and PostgreSQL18.7 archives as resources. Build/conversion
happens on disposable CI, never on the end user's machine. Original server
archive/source SHA pinned; repackage only after verification. Dynamic non-glibc
libraries shipped privately with relative RPATH and license notices. No external
server adoption, sudo or hosts changes at runtime. SQLite stays embedded.

Release0.2.0-alpha.1 is a public prerelease for testers, not a stable/parity claim.
Publish only assets from the exact commit with passed platform jobs and SHA256SUMS.
Primary Linux .deb; macOS DMG. Untested architectures/formats not advertised.
Keep unsigned macOS/Gatekeeper limitation visible. CI proves native installer
roundtrip from bundled resources plus Linux application smoke in a disposable
Ubuntu runner. Record both failures and fixes, link evidence. Never print tokens,
commit secrets or overwrite an existing published tag. User explicitly requested
publication; no redundant final permission prompt.
