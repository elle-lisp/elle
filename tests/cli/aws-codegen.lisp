(elle/epoch 20)
## audited: 2026-11-30
## The AWS generator's REST emitter writes a module that loads, and whose operations call `aws:request` with the bound request.
## tests/cli/overview.md
## docs/stdlib/aws/AGENTS.md
##
## The generator reads `aws-models/<service>.json` under its working
## directory and prints the module, so each scenario writes a small restJson1
## model into a scratch directory and runs the generator there. The module
## loads through `import/load-source` and gets a stand-in client whose
## `request` answers its own arguments, so no request leaves the machine.

(include-file "../runner/lib/harness.lisp")

(def codegen (path/absolute "tools/aws/aws-codegen.lisp"))

(defn member [& traits]
  "A string member of an input shape, carrying TRAITS as name-value pairs."
  {"target" "smithy.api#String" "traits" (struct ;traits)})

# One service and two operations. PutThing binds two URI labels, one of them
# greedy, a required and an optional query parameter, a header and a
# payload; its URI carries a fixed query and the `x-id` the generator drops.
# DeleteThing binds one label and nothing else.
(def model
  {"smithy" "2.0"
   "shapes" {"com.example#Fixture" {"type" "service"
                                    "version" "2026-01-01"
                                    "traits" {"aws.protocols#restJson1" {}}}
             "com.example#PutThing" {"type" "operation"
                                     "input" {"target" "com.example#PutThingInput"}
                                     "traits" {"smithy.api#http" {"method" "PUT"
                                                                  "uri" "/things/{Name}/parts/{Key+}?x-id=PutThing&flag"
                                                                  "code" 200}}}
             "com.example#PutThingInput" {"type" "structure"
                                          "members" {"Name" (member
                                                              "smithy.api#httpLabel"
                                                              {}
                                                              "smithy.api#required"
                                                              {})
                                                     "Key" (member
                                                             "smithy.api#httpLabel"
                                                             {}
                                                             "smithy.api#required"
                                                             {})
                                                     "Version" (member
                                                                 "smithy.api#httpQuery"
                                                                 "version"
                                                                 "smithy.api#required"
                                                                 {})
                                                     "Limit" (member
                                                               "smithy.api#httpQuery"
                                                               "limit")
                                                     "Token" (member
                                                               "smithy.api#httpHeader"
                                                               "X-Token")
                                                     "Payload" (member
                                                                 "smithy.api#httpPayload"
                                                                 {})}}
             "com.example#DeleteThing" {"type" "operation"
                                        "input" {"target" "com.example#DeleteThingInput"}
                                        "traits" {"smithy.api#http" {"method" "DELETE"
                                                                     "uri" "/things/{Name}"
                                                                     "code" 204}}}
             "com.example#DeleteThingInput" {"type" "structure"
                                             "members" {"Name" (member
                                                                 "smithy.api#httpLabel"
                                                                 {}
                                                                 "smithy.api#required"
                                                                 {})}}}})

# A client whose request answers what it was called with.
(def client
  {:request (fn [service method path opts]
              {:service service :method method :path path :opts opts})})

(with-temp-dir dir
  (file/mkdir-all (path/join dir "aws-models"))
  (file/write (path/join dir "aws-models" "fixture.json") (json/serialize model))
  (def gen (elle-run [codegen "--" "fixture"] :cwd dir))

  (eprintln "scenario: the generator writes a restJson1 module")
  (assert (= gen:exit 0) (string "the generator exits 0; stderr: " gen:err))
  (assert (string/contains? gen:err "2 operations (rest-json)")
          (string "the generator reads two REST operations: " gen:err))

  # The counter-factual: an emitter that binds with `let*` and bracketed
  # pairs, which epoch 12 no longer reads. The load then raises "let bindings must
  # have an even number of forms". A `(def opts (or opts {}))` in its place
  # fails too: the new `opts` is in scope inside its own initializer.
  (eprintln "scenario: the generated module loads")
  (def [ok? m] (protect ((import/load-source "fixture.lisp" gen:out) client)))
  (assert ok? (string "the generated module loads: " m "\n" gen:out))
  (assert (= m:api-version "2026-01-01")
          (string "the module exports the model's version: " m:api-version))

  (eprintln "scenario: an operation binds its labels, queries, header and payload")
  (let [r (m:put-thing "k/1" "n" "v2" :limit 10 :token "t" :payload "B")]
    (assert (= r:service :fixture) (string "the service: " r:service))
    (assert (= r:method "PUT") (string "the method: " r:method))
    (assert (= r:path "/things/n/parts/k/1")
            (string "the labels fill the URI, sorted by name: " r:path))
    (assert (= r:opts:query "flag&limit=10&version=v2")
            (string "the fixed query, then each query parameter: " r:opts:query))
    (assert (= r:opts:headers {:x-token "t"})
            (string "the header, by its lowercased name: " r:opts:headers))
    (assert (= r:opts:body "B") (string "the payload is the body: " r:opts:body)))

  (eprintln "scenario: an operation with a label alone sends no query, header or body")
  (let [r (m:delete-thing "n")]
    (assert (= r:method "DELETE") (string "the method: " r:method))
    (assert (= r:path "/things/n") (string "the path: " r:path))
    (assert (nil? r:opts:query) (string "no query: " r:opts:query))
    (assert (= r:opts:headers {}) (string "no header: " r:opts:headers))
    (assert (nil? r:opts:body) (string "no body: " r:opts:body))))

(eprintln "all aws-codegen scenarios passed")
