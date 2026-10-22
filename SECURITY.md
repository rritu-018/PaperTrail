# Security policy

## Supported versions

PaperTrail is a reference implementation under active development. Security
fixes are applied to the `main` branch only. There are no maintained release
branches or long-term support versions.

## Reporting a vulnerability

Please report suspected vulnerabilities privately through GitHub's private
vulnerability reporting:

<https://github.com/rritu-018/PaperTrail/security/advisories/new>

Do not open a public issue for a vulnerability that could expose data or allow
unauthorized access.

A useful report includes:

- the affected area (auth, workspace scoping, uploads, signed file URLs, review,
  exports, worker/jobs, or deployment configuration);
- reproduction steps or a minimal proof of concept;
- the impact you believe is possible;
- the commit or version you tested;
- any relevant logs with secrets and personal data removed.

There is no bug bounty program and no guaranteed response time. Reports are
reviewed on a best-effort basis.

## Security model and known limits

The README documents the implemented controls and their limits. In particular:

- storage is local filesystem by default; application-level encryption at rest,
  S3 storage, malware scanning, SSO/SCIM and distributed rate limiting are not
  implemented;
- password reset delivery requires an external email provider in production;
- the Docker Compose file is a local development/reference setup, not a
  production hardening guide;
- the demo workspace is fictional and must not contain real documents.

Please avoid testing against systems or data you do not own or have permission
to use.
