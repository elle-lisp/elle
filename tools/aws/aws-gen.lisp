(elle/epoch 19)
# audited: 2026-11-29
# Fetches the AWS Smithy models a run names, and generates the Elle API module of each.
# docs/stdlib/aws/README.md
#
#   elle tools/aws/aws-gen.lisp -- s3 dynamodb sts
#
# Run it from the repository root, which the model and module paths below
# resolve against. For each service, it fetches aws-models/{service}.json if
# missing, over HTTPS, then generates lib/aws/{service}.lisp if missing or
# older than the model.
# To force regeneration, delete the generated file first.

(def tls ((import "std/tls") (import "plugin/tls")))
(def http ((import "std/http") :tls tls))

(def services (drop 1 (sys/args)))
(when (empty? services)
  (eprintln "usage: elle tools/aws/aws-gen.lisp -- <service> [service...]")
  (eprintln "       for example s3, dynamodb, lambda, ec2, sqs, sns, sts, iam")
  (error {:error :usage :message "missing service name"}))

# The generator runs on the elle that runs this tool, whatever its build.
(def elle-bin (elle/executable))

(defn stat-of [path]
  "PATH's metadata, or nil when nothing is there; file/stat raises instead."
  (when (path/exists? path) (file/stat path)))

(each service in services
  (def model-path (concat "aws-models/" service ".json"))
  (def output-path (concat "lib/aws/" service ".lisp"))

  # ── Fetch model if missing ────────────────────────────────────────

  (def @model-stat (stat-of model-path))
  (when (nil? model-stat)
    (eprintln service ": fetching model...")
    (let [url (concat "https://raw.githubusercontent.com/awslabs/aws-sdk-rust/main/aws-models/"
                      service ".json")
          result (http:get url)]
      (when (not (= result:status 200))
        (eprintln service ": fetch failed (HTTP " result:status ")")
        (break nil))
      (file/mkdir-all "aws-models")
      (def p (port/open model-path :write))
      (port/write p result:body)
      (port/close p)
      (eprintln "  → " model-path " (" (length (bytes result:body)) " bytes)")
      (assign model-stat (file/stat model-path))))

  # ── Generate if needed ────────────────────────────────────────────

  (def output-stat (stat-of output-path))
  (def needs-gen
    (or (nil? output-stat) (> model-stat:modified output-stat:modified)))

  (if needs-gen
    (let [result (subprocess/system elle-bin
                                    ["tools/aws/aws-codegen.lisp" "--" service])]
      (if (= result:exit 0)
        (let [p (port/open output-path :write)]
          (port/write p (bytes result:stdout))
          (port/close p)
          (let [new-stat (file/stat output-path)]
            (eprintln service ": " output-path " (" new-stat:size " bytes)" " "
                      (string/trim result:stderr))))
        (eprintln service ": codegen failed\n" result:stderr)))
    (eprintln service ": up to date")))
