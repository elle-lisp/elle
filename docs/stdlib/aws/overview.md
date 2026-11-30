# aws

<!-- audited: 2026-11-30 -->

The files behind [aws.lisp](../../../lib/aws.lisp): SigV4 signing, and the generator that writes a service module from a Smithy model.

[aws.md](../aws.md) holds what a caller of the client sees, and how a
generated function takes its arguments. This file holds how the client and
its generator divide.

## Files

| File | Role |
|------|------|
| [aws.lisp](../../../lib/aws.lisp) | Core: one HTTPS request per call, the response reader, chunked decoding, SigV4 through `sigv4.lisp` |
| [sigv4.lisp](../../../lib/aws/sigv4.lisp) | SigV4 signing: the encoded path and query, canonical request, string-to-sign, HMAC key derivation |
| `lib/aws/<service>.lisp` | Generated service modules, one per service, ignored by git |

## The generator

Three tools under `tools/aws/` write the service modules:

| Tool | Input | Output |
|------|-------|--------|
| [aws-gen.lisp](../../../tools/aws/aws-gen.lisp) | Service names | Fetches each missing model, then generates each module that is missing or older than its model |
| [aws-codegen.lisp](../../../tools/aws/aws-codegen.lisp) | `aws-models/<service>.json` | The Elle module, on stdout |
| [fetch-model.lisp](../../../tools/aws/fetch-model.lisp) | Service names | `aws-models/<service>.json`, over HTTPS |

```bash
# One step: fetch the models and generate the modules
elle tools/aws/aws-gen.lisp -- s3 dynamodb sts

# By hand: fetch, then generate
elle tools/aws/fetch-model.lisp -- s3
elle tools/aws/aws-codegen.lisp -- s3 > lib/aws/s3.lisp
```

The models live in `aws-models/`, which git ignores. The tools run on any
build. The fetch tools load the tls plugin beside the `elle` that runs them,
and `aws-gen.lisp` runs the generator on that same `elle`
(`elle/executable`).

## What the generator emits

The generator reads the protocol off the model's service shape:

- **restXml and restJson1**: the HTTP method and the URI template of each
  operation, with its header bindings, and its query as `[key value]` pairs:
  the URI's fixed query but `x-id`, then each query member.
- **awsJson1_0 and awsJson1_1**: `POST /` with an `X-Amz-Target` header and
  a JSON body.
- **awsQuery and ec2Query**: `POST /` with a form body of `Action=`,
  `Version=`, then each member with its value percent-encoded.

A module declares the epoch the generator's templates are written in, so a
later epoch migrates the module when it loads. Raise `template-epoch` in
[aws-codegen.lisp](../../../tools/aws/aws-codegen.lisp) only together with the
templates.

A module is a function of the core client, `(fn [aws] ...)`. Each operation
becomes one `defn` that calls `aws:request` with the service name and the
caller's keywords merged under the request's own. The generator walks the
model's members through `pairs`, which yields them sorted by name, so the
positional parameters come out in that order. The module's header comment
names the version it exports as `:api-version`.

## Invariants

1. A generated file is a derived artifact. Regenerate it; never edit it.
2. [aws.lisp](../../../lib/aws.lisp) and [sigv4.lisp](../../../lib/aws/sigv4.lisp) are hand-written
   and checked in.
3. The generator is deterministic: the same model gives the same output.
