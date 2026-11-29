(elle/epoch 19)
# audited: 2026-11-29
# Downloads the AWS Smithy models a run names, over HTTPS.
# docs/stdlib/aws/README.md
#
#   elle tools/aws/fetch-model.lisp -- s3 dynamodb lambda
#
# Run it from the repository root, which the model paths below resolve against.

(def tls ((import "std/tls") (import "plugin/tls")))
(def http ((import "std/http") :tls tls))

# ── Main ─────────────────────────────────────────────────────────────

(def user-args (drop 1 (sys/args)))
(when (empty? user-args)
  (eprintln "usage: elle tools/aws/fetch-model.lisp -- <service> [service...]")
  (error {:error :usage :message "missing service name"}))

(file/mkdir-all "aws-models")
(each service in user-args
  (def url
    (concat "https://raw.githubusercontent.com/awslabs/aws-sdk-rust/main/aws-models/"
            service ".json"))
  (def dest (concat "aws-models/" service ".json"))
  (eprintln service ": fetching...")
  (def result (http:get url))
  (if (= result:status 200)
    (let [p (port/open dest :write)]
      (port/write p result:body)
      (port/close p)
      (eprintln "  → " dest " (" (length (bytes result:body)) " bytes)"))
    (eprintln "  FAILED (HTTP " result:status ")")))
