# aws

<!-- audited: 2026-12-04 -->

An AWS client in Elle: SigV4 signing, HTTPS over the tls plugin, and service modules generated from AWS Smithy models.

[aws/overview.md](aws/overview.md) holds the files, the generator and the
invariants. This guide holds what a caller needs.

## Loading

The core client takes three plugins by name: `(import "plugin/crypto")`
for SHA-256 and HMAC, `(import "plugin/jiff")` for the signing
timestamp, and the `std/tls` module built from `(import "plugin/tls")`:

```lisp
(defn aws-client [crypto jiff tls-plugin]
  "The core AWS client."
  ((import "std/aws") :crypto crypto :jiff jiff
                      :tls ((import "std/tls") tls-plugin)))
```

The credentials are the `:creds` argument, a struct of `:access-key`,
`:secret-key` and an optional `:session-token`. Without it, a call of the
module reads them from `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` and
`AWS_SESSION_TOKEN`. The default region is `AWS_DEFAULT_REGION`, then
`AWS_REGION`, then `us-east-1`.

## A request

The core client exports one function, `aws:request`. It takes a service
name, a method, a path, and an optional struct of `:region`, `:query`,
`:headers`, `:body`, `:raw` and `:tls-opts`:

```lisp
(defn list-buckets [aws]
  "S3's ListBuckets answer for us-east-1."
  (aws:request "s3" "GET" "/" {:region "us-east-1"}))
```

The path and `:query` go in unencoded, and the client encodes both as SigV4
signs them. `:query` is a sequence of `[key value]` pairs, sent sorted, and a
nil value sends the key alone. A query string is refused with a
`:type-error`, because a value holding `&` or `=` cannot be split back out:

```lisp
(defn list-objects [aws bucket prefix]
  "Up to two keys of BUCKET that start with PREFIX."
  (aws:request "s3" "GET" (string "/" bucket)
               {:query [["list-type" "2"] ["prefix" prefix] ["max-keys" "2"]]}))
```

Each request opens its own TLS connection and closes it. A `:tls-opts` in
the struct is the options struct that connection passes to `tls:connect`
([tls](tls.md) owns the keys). The answer is
`{:status :headers :body}`. The body is parsed JSON when the content type
names JSON, a string when it names text or XML, and bytes otherwise;
`:raw true` keeps the bytes.

## Generated service modules

Generate a module with the tools, then pass it the core client:

```bash
elle tools/aws/aws-gen.lisp -- s3 dynamodb sts
```

```lisp
(defn aws-services [aws]
  "The generated S3, DynamoDB and STS modules."
  {:s3       ((import "std/aws/s3") aws)
   :dynamodb ((import "std/aws/dynamodb") aws)
   :sts      ((import "std/aws/sts") aws)})
```

A generated function takes its required members positionally, sorted by
member name, and every other member as a keyword argument. For a REST
service, the required members are the URI labels, then the required query
parameters, each group sorted by name. `:region` and the other keys `aws:request` reads pass through
as keyword arguments too. Every module exports `:api-version`:

```lisp
(defn aws-examples [services]
  "One call to each generated module."
  (let [s3 services:s3
        dynamodb services:dynamodb
        sts services:sts]
    [(s3:get-object "my-bucket" "path/to/key" :range "bytes=0-99")
     (dynamodb:get-item {"id" {"S" "123"}} "my-table")   ; Key, then TableName
     (sts:assume-role "arn:aws:iam::123:role/foo" "session"
                      :duration-seconds "3600")
     s3:api-version]))
```
