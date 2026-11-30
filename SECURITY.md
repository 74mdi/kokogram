# Security

## Reporting

Open a private security advisory on this repository (Security tab, then
"Report a vulnerability"). Please do not file public issues for security
problems.

## Scope

Kokogram is pre-release and has had no independent audit of its own code. The
encryption library, vodozemac, has had a public audit; Kokogram's use of it has not.
The design and threat model are in `docs/crypto.md`, including what is not protected
(metadata, server-side key substitution until you compare safety numbers, a
compromised device). Do not trust this code with secrets that matter until it has
been reviewed.
