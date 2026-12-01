(elle/epoch 22)
;; audited: 2026-12-01
;; Small Smithy models, and the AWS generator run on one and its module loaded against a stand-in client.
;; tests/cli/overview.md
;; docs/stdlib/aws/overview.md
;;
;; Splice this after the runner's harness, whose elle-run it reads. The
;; generator reads `aws-models/<service>.json` under its working directory and
;; prints the module, so `generate` writes the model into a scratch directory
;; and runs the generator there. The module loads through
;; `import/load-source` and gets a stand-in client whose `request` answers its
;; own arguments, so no request leaves the machine.

(def codegen (path/absolute "tools/aws/aws-codegen.lisp"))

; ── Smithy shapes ────────────────────────────────────────────────────

(defn service [protocol]
  "The service shape of a model that speaks PROTOCOL."
  {"type" "service" "version" "2026-01-01" "traits" {protocol {}}})

(defn operation [input & traits]
  "An operation shape whose input is the shape INPUT, or that has none when
   INPUT is nil."
  (let [op {"type" "operation" "traits" (struct ...traits)}]
    (if (nil? input) op (put op "input" {"target" input}))))

(defn structure [members]
  "An input shape holding MEMBERS, a struct of name to member shape."
  {"type" "structure" "members" members})

(defn member [& traits]
  "A string member, carrying TRAITS as name-value pairs."
  {"target" "smithy.api#String" "traits" (struct ...traits)})

(def required ["smithy.api#required" {}])

; ── The run ──────────────────────────────────────────────────────────

; A client whose request answers what it was called with.
(def client
  {:request (fn [service method path opts]
              {:service service :method method :path path :opts opts})})

(defn generate [model banner]
  "Write MODEL as the service `fixture`, run the generator on it, and answer
   the module it prints, loaded against the stand-in client. BANNER is what
   the generator reports on stderr."
  (with-temp-dir dir
    (file/mkdir-all (path/join dir "aws-models"))
    (file/write (path/join dir "aws-models" "fixture.json")
                (json/serialize model))
    (let [gen (elle-run [codegen "--" "fixture"] :cwd dir)]
      (assert (= gen:exit 0) (string "the generator exits 0; stderr: " gen:err))
      (assert (string/contains? gen:err banner)
              (string "the generator reports " banner ": " gen:err))
      ; The counter-factual: a module with no epoch line compiles under the
      ; newest epoch, so the next epoch that changes a template's meaning
      ; breaks it where a declared epoch would have migrated it. A header
      ; comment above the line is read under the newest epoch too, so the
      ; declaration comes first.
      (assert (string/starts-with? gen:out "(elle/epoch ")
              (string "the module declares its epoch as its first form:\n"
                      gen:out))
      (let [[ok? m] (protect ((import/load-source "fixture.lisp" gen:out) client))]
        (assert ok? (string "the generated module loads: " m "\n" gen:out))
        (assert (= m:api-version "2026-01-01")
                (string "the module exports the model's version: " m:api-version))
        m))))
