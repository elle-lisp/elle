(elle/epoch 20)
## audited: 2026-11-30
## The AWS generator writes, for each protocol, a module that loads and whose operations call `aws:request` with the bound request.
## tests/cli/overview.md
## docs/stdlib/aws/AGENTS.md
##
## The generator reads `aws-models/<service>.json` under its working
## directory and prints the module, so each scenario writes a small model into
## a scratch directory and runs the generator there. The module loads through
## `import/load-source` and gets a stand-in client whose `request` answers its
## own arguments, so no request leaves the machine.

(include-file "../runner/lib/harness.lisp")

(def codegen (path/absolute "tools/aws/aws-codegen.lisp"))

# ── Smithy shapes ────────────────────────────────────────────────────

(defn service [protocol]
  "The service shape of a model that speaks PROTOCOL."
  {"type" "service" "version" "2026-01-01" "traits" {protocol {}}})

(defn operation [input & traits]
  "An operation shape whose input is the shape INPUT."
  {"type" "operation" "input" {"target" input} "traits" (struct ;traits)})

(defn http [method uri]
  "The HTTP binding of a REST operation."
  {"method" method "uri" uri "code" 200})

(defn structure [& members]
  "An input shape holding MEMBERS, as name-shape pairs."
  {"type" "structure" "members" (struct ;members)})

(defn member [& traits]
  "A string member, carrying TRAITS as name-value pairs."
  {"target" "smithy.api#String" "traits" (struct ;traits)})

(def label ["smithy.api#httpLabel" {}])
(def required ["smithy.api#required" {}])

# ── The run ──────────────────────────────────────────────────────────

# A client whose request answers what it was called with.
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
      (let [[ok? m] (protect ((import/load-source "fixture.lisp" gen:out) client))]
        (assert ok? (string "the generated module loads: " m "\n" gen:out))
        (assert (= m:api-version "2026-01-01")
                (string "the module exports the model's version: " m:api-version))
        m))))

# ── restJson1 ────────────────────────────────────────────────────────

# PutThing binds two URI labels, one of them greedy, a required and an
# optional query parameter, a header and a payload; its URI carries a fixed
# query and the `x-id` the generator drops. DeleteThing binds one label and
# nothing else.
(def rest-model
  {"shapes" {"com.example#Fixture" (service "aws.protocols#restJson1")
             "com.example#PutThing" (operation "com.example#PutThingInput"
                                      "smithy.api#http"
                                      (http "PUT"
                                        "/things/{Name}/parts/{Key+}?x-id=PutThing&flag"))
             "com.example#PutThingInput" (structure "Name"
                                           (member ;label ;required) "Key"
                                           (member ;label ;required) "Version"
                                           (member "smithy.api#httpQuery"
                                             "version" ;required) "Limit"
                                           (member "smithy.api#httpQuery"
                                             "limit") "Token"
                                           (member "smithy.api#httpHeader"
                                             "X-Token") "Payload"
                                           (member "smithy.api#httpPayload" {}))
             "com.example#DeleteThing" (operation "com.example#DeleteThingInput"
                                         "smithy.api#http"
                                         (http "DELETE" "/things/{Name}"))
             "com.example#DeleteThingInput" (structure "Name"
                                              (member ;label ;required))}})

# The counter-factual: an emitter that binds with `let*` and bracketed pairs,
# which epoch 12 no longer reads. The load then raises "let bindings must
# have an even number of forms". A `(def opts (or opts {}))` in its place
# fails too: the new `opts` is in scope inside its own initializer.
(eprintln "scenario: the generator writes a restJson1 module that loads")
(def rest (generate rest-model "2 operations (rest-json)"))

(eprintln "scenario: a REST operation binds its labels, queries, header and payload")
(let [r (rest:put-thing "k/1" "n" "v2" :limit 10 :token "t" :payload "B")]
  (assert (= r:service :fixture) (string "the service: " r:service))
  (assert (= r:method "PUT") (string "the method: " r:method))
  (assert (= r:path "/things/n/parts/k/1")
          (string "the labels fill the URI, sorted by name: " r:path))
  (assert (= r:opts:query "flag&limit=10&version=v2")
          (string "the fixed query, then each query parameter: " r:opts:query))
  (assert (= r:opts:headers {:x-token "t"})
          (string "the header, by its lowercased name: " r:opts:headers))
  (assert (= r:opts:body "B") (string "the payload is the body: " r:opts:body)))

(eprintln "scenario: a REST operation with a label alone sends no query, header or body")
(let [r (rest:delete-thing "n")]
  (assert (= r:method "DELETE") (string "the method: " r:method))
  (assert (= r:path "/things/n") (string "the path: " r:path))
  (assert (nil? r:opts:query) (string "no query: " r:opts:query))
  (assert (= r:opts:headers {}) (string "no header: " r:opts:headers))
  (assert (nil? r:opts:body) (string "no body: " r:opts:body)))

# ── awsJson1_1 and awsQuery ──────────────────────────────────────────

# GetThing takes a required and an optional member, and has no HTTP binding:
# both protocols post every operation to `/`.
(defn rpc-model [protocol]
  {"shapes" {"com.example#Fixture" (service protocol)
             "com.example#GetThing" (operation "com.example#GetThingInput")
             "com.example#GetThingInput" (structure "Name" (member ;required)
                                           "Limit" (member))}})

# The counter-factual: the `(def opts (or opts {}))` both emitters opened an
# operation with, and the awsJson emitter's `json/stringify`, which no
# primitive answers. Each fails the load.
(eprintln "scenario: the generator writes an awsJson1_1 module that loads")
(def aws-json
  (generate (rpc-model "aws.protocols#awsJson1_1") "1 operations (aws-json)"))

(eprintln "scenario: an awsJson operation posts its members as a JSON body")
(let [r (aws-json:get-thing "n" :limit "5")
      body (json/parse r:opts:body)]
  (assert (= r:method "POST") (string "the method: " r:method))
  (assert (= r:path "/") (string "the path: " r:path))
  (assert (= r:opts:headers
             {:x-amz-target "Fixture.GetThing"
              :content-type "application/x-amz-json-1.1"})
          (string "the target and the protocol version: " r:opts:headers))
  (assert (and (= (length body) 2) (= (get body "Name") "n")
               (= (get body "Limit") "5"))
          (string "both members, by their model names: " r:opts:body)))

(let [r (aws-json:get-thing "n")
      body (json/parse r:opts:body)]
  (assert (and (= (length body) 1) (= (get body "Name") "n"))
          (string "an absent keyword stays out of the body: " body)))

(eprintln "scenario: the generator writes an awsQuery module that loads")
(def aws-query
  (generate (rpc-model "aws.protocols#awsQuery") "1 operations (aws-query)"))

(eprintln "scenario: an awsQuery operation posts its action and members as a form")
(let [r (aws-query:get-thing "n" :limit "5")]
  (assert (= r:method "POST") (string "the method: " r:method))
  (assert (= r:path "/") (string "the path: " r:path))
  (assert (= r:opts:headers {:content-type "application/x-www-form-urlencoded"})
          (string "the form's content type: " r:opts:headers))
  (assert (= r:opts:body "Action=GetThing&Name=n&Limit=5")
          (string "the action, then the required, then the optional member: "
                  r:opts:body)))

(let [r (aws-query:get-thing "n")]
  (assert (= r:opts:body "Action=GetThing&Name=n")
          (string "an absent keyword stays out of the form: " r:opts:body)))

(eprintln "all aws-codegen scenarios passed")
