(elle/epoch 22)
; audited: 2026-12-04
; std/aws signs the query and the path it sends, as the AWS SigV4 test suite and the S3 examples sign them.
; docs/stdlib/aws/overview.md
;
; The suite's vectors come from aws-signing-test-suite/v4, shipped with the
; aws-sigv4 crate; the S3 examples from the S3 API reference. The signatures
; of the aws:request scenarios were computed with openssl, by a procedure that
; reproduces both. A stand-in clock answers the vectors' timestamp, and a
; stand-in tls keeps what a request writes.

(def [crypto-ok? crypto] (protect (import "plugin/crypto")))
(unless crypto-ok? (error {:error :gated :reason "plugin/crypto not available"}))

(defn clock [stamp]
  "A jiff module whose every timestamp formats as STAMP."
  {:timestamp (fn [] nil) :temporal/format (fn [_ _] stamp)})

(defn signature [headers]
  "The hex signature that closes the authorization header in HEADERS."
  (let [auth headers:authorization]
    (slice auth (+ (string/find auth "Signature=") 10))))

; ── The suite: a service other than S3 ──────────────────────────────

(def suite
  (struct :access-key "AKIDEXAMPLE"
          :secret-key "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY"))
(def suite-sigv4 ((import "std/aws/sigv4") crypto (clock "20150830T123600Z")))

(defn suite-sign [path query &opt creds]
  "Sign the suite's GET of PATH with QUERY, as `service` in us-east-1, with
   CREDS or the suite's credentials."
  (suite-sigv4:sign "GET" path query nil "example.amazonaws.com"
                    (or creds suite) "us-east-1" "service"))

; The counter-factual: a signer that signs `x-amz-content-sha256` for every
; service reads the right query and still misses every vector here, because
; the suite signs that header for S3 alone.
(assert (= (get (suite-sign "/" nil) :authorization)
           (concat "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/"
                   "service/aws4_request, SignedHeaders=host;x-amz-date, "
                   "Signature=5fa00fa31553b73ebf1942676e86291e8372ff2a2260956d9b8aae1d763fbf31"))
        "get-vanilla: host and date are the signed headers")

(assert (= (signature (suite-sign "/" [["Param2" "value2"] ["Param1" "value1"]]))
           "b97d918cfa904a5beff61c982a1b6f458b799221646efd99d3219ec94cdf2500")
        "get-vanilla-query-order-key-case: the pairs sort by key")

; A signer that sorts the raw keys puts "Param" before "ሴ"; encoded, "%E1"
; sorts first.
(assert (= (signature (suite-sign "/"
                                  [["Param-3" "Value3"] ["Param" "Value2"]
                                   ["ሴ" "Value1"]]))
           "371d3713e185cc334048618a97f809c9ffe339c62934c032af5a0e595648fcac")
        "get-vanilla-query-order-encoded: the pairs sort by encoded key")

(assert (= (signature (suite-sign "/" [["ሴ" "bar"]]))
           "2cdec8eed098649ff3a119c94853b13c643bcf08f8b0a1d91e12c9027818dd04")
        "get-vanilla-utf8-query: a key encodes its UTF-8 bytes")

; Outside S3 the canonical URI encodes the path as sent once more.
(assert (= (signature (suite-sign "/ሴ" nil))
           "8318018e0b0f223aa2bbf98705b62bb787dc9c0e678f255a891fd03141be5d85")
        "get-utf8: the canonical URI encodes the path")

(assert (= (signature (suite-sign "/example space/" nil))
           "652487583200325589f1fba4c7e578f72c47cb61beeca81406b39ddec1366741")
        "get-space-unnormalized: the canonical URI encodes a space")

(let [token "6e86291e8372ff2a2260956d9b8aae1d763fbf315fa00fa31553b73ebf194267"
      h (suite-sign "/" nil (merge suite {:session-token token}))]
  (assert (= (signature h)
             "07ec1639c89043aa0e3e2de82b96708f198cceab042d4a97044c66dd9f74e7f8")
          "get-vanilla-with-session-token: the token is a signed header")
  (assert (= h:x-amz-security-token token) "the token is sent"))

; ── The S3 examples ──────────────────────────────────────────────────

(def s3-creds
  (struct :access-key "AKIAIOSFODNN7EXAMPLE"
          :secret-key "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY"))
(def s3-clock (clock "20130524T000000Z"))
(def s3-sigv4 ((import "std/aws/sigv4") crypto s3-clock))

(defn s3-sign [query]
  "Sign the S3 examples' GET of the bucket root with QUERY."
  (s3-sigv4:sign "GET" "/" query nil "examplebucket.s3.amazonaws.com" s3-creds
                 "us-east-1" "s3"))

(let [h (s3-sign [["max-keys" "2"] ["prefix" "J"]])]
  (assert (= (signature h)
             "34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7")
          "S3 list objects: the query is signed")
  (assert (= h:x-amz-content-sha256
             "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
          "S3 signs and sends the payload hash"))

; A key with no value signs as `lifecycle=`.
(assert (= (signature (s3-sign [["lifecycle" nil]]))
           "fea454ca298b7da1c68078a5d1bdbfbbe0d65c699e0f91ac7a200a0136783543")
        "S3 get bucket lifecycle: a key with no value")

; ── aws:request ──────────────────────────────────────────────────────

(defn stand-in-tls []
  "A tls module that keeps each string a request writes, and answers 200 with
   no body."
  (def sent @[])
  (def lines ["HTTP/1.1 200 OK\r\n" "\r\n"])
  (def @at 0)
  {:sent sent
   :connect (fn [host _ & _] host)
   :write (fn [_ s]
            (push sent s)
            nil)
   :read-line (fn [_]
                (when (< at (length lines))
                  (assign at (inc at))
                  (get lines (dec at))))
   :read (fn [_ _] nil)
   :close (fn [_] nil)})

(defn request [service path query line sig]
  "Assert that aws:request's GET of PATH with QUERY from SERVICE in us-east-1
   writes the request line LINE and signs with SIG."
  (let [tls (stand-in-tls)
        aws ((import "std/aws") :crypto crypto :jiff s3-clock :tls tls
                                :creds s3-creds)
        r (aws:request service "GET" path {:region "us-east-1" :query query})
        auth (filter (fn [s] (string/starts-with? s "Authorization: ")) tls:sent)
        signed (signature {:authorization (first auth)})]
    (assert (= r:status 200) "the stand-in answers 200")
    (assert (= (first tls:sent) (concat line "\r\n"))
            (string service ": the request line: " (first tls:sent)))
    (assert (= signed (concat sig "\r\n"))
            (string service ": the signature: " signed))))

; The counter-factual: a request that sends the query but signs none, which
; AWS answers with SignatureDoesNotMatch. The request line encodes and sorts
; what it sends.
(request "s3" "/examplebucket/my photos/"
         [["prefix" "a&b c"] ["list-type" "2"] ["acl" nil]]
         "GET /examplebucket/my%20photos/?acl&list-type=2&prefix=a%26b%20c HTTP/1.1"
         "ce6bd205a75b15d6c48fed6cfb724131e6bdf305786571718b4506487167306d")

; The request line encodes the path once; a service other than S3 signs it
; encoded twice.
(request "service" "/a b/c=d" [["k" "v w"]] "GET /a%20b/c%3Dd?k=v%20w HTTP/1.1"
         "b203e63013ebb10fc1cefc51b5dbe5cd5cba480c59887283367a512ba6834560")

; A joined string cannot be split back into pairs when a value holds `&`.
(let [[ok? err] (protect (request "s3" "/" "a=1&b=2" "" ""))]
  (assert (not ok?) "a query string is refused")
  (assert (= err:error :type-error) (string "a type error: " err)))
