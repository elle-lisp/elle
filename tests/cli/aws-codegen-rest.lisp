(elle/epoch 20)
## audited: 2026-11-30
## The AWS generator writes a restJson1 module that loads and whose operations call `aws:request` with the bound request.
## tests/cli/overview.md
## docs/stdlib/aws/overview.md
##
## Each scenario reads the module the generator wrote from one small model,
## loaded against a stand-in client that answers its own arguments
## (lib/aws-codegen.lisp).

(include-file "../runner/lib/harness.lisp")
(include-file "lib/aws-codegen.lisp")

(defn http [method uri]
  "The HTTP binding of a REST operation."
  {"method" method "uri" uri "code" 200})

(def label ["smithy.api#httpLabel" {}])

# PutThing binds two URI labels, one of them greedy, a required and an
# optional query parameter, a header and a payload; its URI carries a fixed
# query and the `x-id` the generator drops. DeleteThing binds one label and
# nothing else, and ListThings has no input at all.
(def put-thing-input
  (structure {"Name" (member ;label ;required)
              "Key" (member ;label ;required)
              "Version" (member "smithy.api#httpQuery" "version" ;required)
              "Limit" (member "smithy.api#httpQuery" "limit")
              "Token" (member "smithy.api#httpHeader" "X-Token")
              "Payload" (member "smithy.api#httpPayload" {})}))
(def put-thing-uri "/things/{Name}/parts/{Key+}?x-id=PutThing&flag")

(def rest-model
  {"shapes" {"com.example#Fixture" (service "aws.protocols#restJson1")
             "com.example#PutThing" (operation "com.example#PutThingInput"
                                      "smithy.api#http"
                                      (http "PUT" put-thing-uri))
             "com.example#PutThingInput" put-thing-input
             "com.example#DeleteThing" (operation "com.example#DeleteThingInput"
                                         "smithy.api#http"
                                         (http "DELETE" "/things/{Name}"))
             "com.example#DeleteThingInput" (structure
                                              {"Name" (member ;label ;required)})
             "com.example#ListThings" (operation nil "smithy.api#http"
                                        (http "GET" "/things"))}})

# The counter-factual: an emitter that binds with `let*` and bracketed pairs,
# which epoch 7 stopped reading. The load then raises "let bindings must
# have an even number of forms". A `(def opts (or opts {}))` in its place
# fails too: the new `opts` is in scope inside its own initializer.
(eprintln "scenario: the generator writes a restJson1 module that loads")
(def rest (generate rest-model "3 operations (rest-json)"))

(eprintln "scenario: a REST operation binds its labels, queries, header and payload")
(let [r (rest:put-thing "k/1" "n" "v2" :limit 10 :token "t" :payload "B")]
  (assert (= r:service :fixture) (string "the service: " r:service))
  (assert (= r:method "PUT") (string "the method: " r:method))
  (assert (= r:path "/things/n/parts/k/1")
          (string "the labels fill the URI, sorted by name: " r:path))
  (assert (= r:opts:query [["flag" nil] ["limit" "10"] ["version" "v2"]])
          (string "the fixed query, then each query parameter, as pairs: "
                  r:opts:query))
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

# The counter-factual: an emitter that guards a missing input with
# `(when (nil? input-ref) nil)`, which returns from nothing. It goes on to
# `(get nil "target")`, and the generator stops with a type-error.
(eprintln "scenario: a REST operation with no input takes keywords alone")
(let [r (rest:list-things :region "eu-west-1")]
  (assert (= r:method "GET") (string "the method: " r:method))
  (assert (= r:path "/things") (string "the path: " r:path))
  (assert (= r:opts:region "eu-west-1")
          (string "a keyword passes through to the request: " r:opts))
  (assert (nil? r:opts:body) (string "no body: " r:opts:body)))

(eprintln "all aws-codegen-rest scenarios passed")
