# Security Policy

## Report a Vulnerability

Please don't report security vulnerabilities in public issues. Report them privately through GitHub instead: on the repository's **Security** tab, choose **Report a vulnerability**.

Include what you found, how to reproduce it and the affected version. We'll acknowledge the report, keep you updated while we work on a fix, and agree a disclosure date with you. We prefer to disclose as soon as a fix or mitigation is available.

### When Should I Report a Vulnerability?

- You think you discovered a potential security vulnerability in core-dump-handler
- You are unsure how a vulnerability affects core-dump-handler
- You think you discovered a vulnerability in another project that core-dump-handler depends on. For projects with their own vulnerability reporting and disclosure process, please report it directly there

### When Should I NOT Report a Vulnerability?

- You need help tuning core-dump-handler components for security
- You need help applying security related updates
- Your issue is not security related

## Supported Versions

Versions are expressed as x.y.z, where x is the major version, y is the minor version, and z is the patch version, following [Semantic Versioning](https://semver.org/) terminology.

Only the most recent release is supported. Fixes go into the next release and are not back-ported.

This repository's releases start at v10.0.0. v9.0.0 and earlier are IBM's original releases: they aren't supported here, and their images on quay.io/icdh don't receive fixes from this repository.
