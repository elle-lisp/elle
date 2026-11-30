(elle/epoch 20)
## audited: 2026-11-30
## The AWS generator writes awsJson1_1 and awsQuery modules that load and whose operations post the bound body to `/`.
## tests/cli/overview.md
## docs/stdlib/aws/overview.md
##
## Each scenario reads the module the generator wrote from one small model,
## loaded against a stand-in client that answers its own arguments
## (lib/aws-codegen.lisp).

(include-file "../runner/lib/harness.lisp")
(include-file "lib/aws-codegen.lisp")

# GetThing takes a required and an optional member, and has no HTTP binding:
# both protocols post every operation to `/`. Ping has no input.
(defn rpc-model [protocol]
  {"shapes" {"com.example#Fixture" (service protocol)
             "com.example#GetThing" (operation "com.example#GetThingInput")
             "com.example#GetThingInput" (structure
                                           {"Name" (member ;required)
                                            "Limit" (member)})
             "com.example#Ping" (operation nil)}})

# ── awsJson1_1 ───────────────────────────────────────────────────────

# The counter-factual: the `(def opts (or opts {}))` both emitters opened an
# operation with, and the awsJson emitter's `json/stringify`, which no
# primitive answers. Each fails the load.
(eprintln "scenario: the generator writes an awsJson1_1 module that loads")
(def aws-json
  (generate (rpc-model "aws.protocols#awsJson1_1") "2 operations (aws-json)"))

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

(eprintln "scenario: an awsJson operation with no input posts an empty object")
(let [r (aws-json:ping)]
  (assert (= r:opts:headers:x-amz-target "Fixture.Ping")
          (string "the target: " r:opts:headers))
  (assert (= (length (json/parse r:opts:body)) 0)
          (string "an empty body: " r:opts:body)))

# The counter-factual: an emitter that hands `request` a literal struct, so
# the keys `aws:request` reads never reach it.
(eprintln "scenario: an awsJson call passes :region through to the request")
(let [r (aws-json:get-thing "n" :region "eu-west-1")]
  (assert (= r:opts:region "eu-west-1") (string "the region: " r:opts))
  (assert (= r:opts:headers:x-amz-target "Fixture.GetThing")
          (string "the request's own keys win: " r:opts)))

# ── awsQuery ─────────────────────────────────────────────────────────

(eprintln "scenario: the generator writes an awsQuery module that loads")
(def aws-query
  (generate (rpc-model "aws.protocols#awsQuery") "2 operations (aws-query)"))

# The counter-factual: a form of `Action=` and the members alone. The awsQuery
# protocol also sends `Version=`, the model's service version, on every call.
(eprintln "scenario: an awsQuery operation posts its action, version and members as a form")
(let [r (aws-query:get-thing "n" :limit "5")]
  (assert (= r:method "POST") (string "the method: " r:method))
  (assert (= r:path "/") (string "the path: " r:path))
  (assert (= r:opts:headers {:content-type "application/x-www-form-urlencoded"})
          (string "the form's content type: " r:opts:headers))
  (assert (= r:opts:body "Action=GetThing&Version=2026-01-01&Name=n&Limit=5")
          (string "the action and version, then the required, then the optional member: "
                  r:opts:body)))

(let [r (aws-query:get-thing "n")]
  (assert (= r:opts:body "Action=GetThing&Version=2026-01-01&Name=n")
          (string "an absent keyword stays out of the form: " r:opts:body)))

# The counter-factual: an emitter that joins `Name=value` unencoded, so `&`
# starts a parameter of its own and `+` decodes as a space.
(eprintln "scenario: an awsQuery operation encodes each value of its form")
(let [r (aws-query:get-thing "a&b=c d" :limit "5+1")]
  (assert (= r:opts:body
             "Action=GetThing&Version=2026-01-01&Name=a%26b%3Dc%20d&Limit=5%2B1")
          (string "each member's value is percent-encoded: " r:opts:body)))

(eprintln "scenario: an awsQuery operation with no input posts its action alone")
(let [r (aws-query:ping)]
  (assert (= r:opts:body "Action=Ping&Version=2026-01-01")
          (string "the action: " r:opts:body)))

(eprintln "scenario: an awsQuery call passes :region through to the request")
(let [r (aws-query:get-thing "n" :region "eu-west-1")]
  (assert (= r:opts:region "eu-west-1") (string "the region: " r:opts))
  (assert (= r:opts:body "Action=GetThing&Version=2026-01-01&Name=n")
          (string "the request's own keys win: " r:opts)))

(eprintln "all aws-codegen-rpc scenarios passed")
