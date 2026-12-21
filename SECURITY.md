# Security Policy

## Supported Versions

| Version | Supported          |
| ------- | ------------------ |
| 0.1.x   | :white_check_mark: |
| < 0.1   | :x:                |

## Reporting a Vulnerability

Please do **not** report security vulnerabilities through public GitHub issues.

Instead, send a detailed report to **opensource@karpiskojedne.example** including:

* A description of the vulnerability and its impact
* Steps to reproduce the issue
* Affected versions and components
* Suggested remediation (if any)

We will acknowledge receipt within 48 hours and provide an initial assessment
within 7 business days.

## Security Considerations for Beryllium

Beryllium is a Minecraft server engine. Key security design decisions:

* Network input is validated at the packet-decoding boundary.
* No `unsafe` code is used unless explicitly marked and reviewed.
* The server runs as a non-root user in Docker.
* Configuration secrets (if any) should be supplied via environment variables,
  never committed to the repository.

## Disclosure Policy

We follow coordinated disclosure. We will not publicly disclose a vulnerability
until a fix is available or a reasonable remediation period has elapsed.
