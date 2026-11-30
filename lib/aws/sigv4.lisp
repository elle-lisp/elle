(elle/epoch 20)
## audited: 2026-11-30
## AWS Signature Version 4: the canonical request, the string to sign and the signing key, over crypto and jiff passed in.
## docs/stdlib/aws/overview.md
##
## Usage:
##   (def sigv4 ((import "std/aws/sigv4") (import "plugin/crypto")
##                                        (import "plugin/jiff")))
##   (sigv4:sign "GET" "/" [["list-type" "2"]] nil
##               "s3.us-east-1.amazonaws.com" creds "us-east-1" "s3")

(fn [crypto jiff]
  (def sha256 (get crypto :sha256))
  (def hmac-sha256 (get crypto :hmac-sha256))
  (def ts-now (get jiff :timestamp))
  (def ts-format (get jiff :temporal/format))

  # ── Encoding ─────────────────────────────────────────────────────────

  (defn encode-path [path]
    "PATH with each segment between slashes URI-encoded, the slashes kept."
    (string/join (map uri-encode (string/split path "/")) "/"))

  (defn encoded-query [query]
    "QUERY, a sequence of [key value] pairs, as [key value] pairs of encoded
     strings sorted by key, then value. A nil value stays nil: a key sent
     without one."
    (when (string? query)
      (error {:error :type-error
              :message "aws: a query is [key value] pairs, not a string"}))
    (sort (map (fn [[k v]]
                 [(uri-encode (string k)) (when v (uri-encode (string v)))])
               (or query []))))

  (defn query-string [query]
    "QUERY as the request line sends it: encoded, sorted, and a key without a
     value bare. Empty for no pairs."
    (string/join (map (fn [[k v]] (if v (concat k "=" v) k))
                      (encoded-query query)) "&"))

  # ── The canonical request ────────────────────────────────────────────

  (defn canonical-query [query]
    "QUERY as SigV4 signs it: a key without a value signs as `key=`."
    (string/join (map (fn [[k v]] (concat k "=" (or v "")))
                      (encoded-query query)) "&"))

  (defn canonical-uri [path service]
    "The path SERVICE signs for PATH, the path as sent. S3 signs it as sent;
     every other service encodes it once more."
    (if (= service "s3") path (encode-path path)))

  (defn payload-hash [body]
    "SHA-256 hex digest of the request body (empty string if nil)."
    (bytes->hex (sha256 (or body ""))))

  (defn canonical-headers [pairs]
    "Canonical headers string from sorted [name value] pairs."
    (string/join (map (fn [[name value]]
                        (string/join [(string/lowercase name) ":"
                                      (string/trim value) "\n"] "")) pairs) ""))

  (defn signed-header-names [pairs]
    "Semicolon-separated lowercase header names."
    (string/join (map (fn [[name _]] (string/lowercase name)) pairs) ";"))

  (defn canonical-request [method uri query pairs body-hash]
    "Build the canonical request string."
    (string/join [method "\n" uri "\n" query "\n" (canonical-headers pairs) "\n"
                  (signed-header-names pairs) "\n" body-hash] ""))

  (defn string-to-sign [datetime scope creq]
    "Build the string-to-sign."
    (string/join ["AWS4-HMAC-SHA256\n" datetime "\n" scope "\n"
                  (bytes->hex (sha256 creq))] ""))

  (defn derive-key [secret date region service]
    "Derive the signing key via HMAC chain."
    (-> (concat "AWS4" secret)
        (hmac-sha256 date)
        (hmac-sha256 region)
        (hmac-sha256 service)
        (hmac-sha256 "aws4_request")))

  # ── Signing ──────────────────────────────────────────────────────────

  (defn sign-headers [method path query body host creds region service]
    "The headers that sign a request: :host, :x-amz-date and :authorization,
     with :x-amz-content-sha256 for S3 and :x-amz-security-token when CREDS
     carry a session token.

     PATH is the path as the request line sends it, encoded once (see
     `encode-path`). QUERY is a sequence of unencoded [key value] pairs, or nil."
    (let* [datetime (ts-format "%Y%m%dT%H%M%SZ" (ts-now))
           date (slice datetime 0 8)
           hash (payload-hash body)
           token creds:session-token
           sent (merge (if (= service "s3")
                         {:host host
                          :x-amz-date datetime
                          :x-amz-content-sha256 hash}
                         {:host host :x-amz-date datetime})
                       (if (nil? token) {} {:x-amz-security-token token}))
           signed (sort (map (fn [[k v]] [(string k) v]) (pairs sent)))
           scope (string/join [date region service "aws4_request"] "/")
           creq (canonical-request method (canonical-uri path service)
                                   (canonical-query query) signed hash)
           sts (string-to-sign datetime scope creq)
           key (derive-key creds:secret-key date region service)
           sig (bytes->hex (hmac-sha256 key sts))]
      (put sent
           :authorization (string/join ["AWS4-HMAC-SHA256 Credential="
                                        creds:access-key "/" scope
                                        ", SignedHeaders="
                                        (signed-header-names signed)
                                        ", Signature=" sig] ""))))

  {:sign sign-headers :encode-path encode-path :query-string query-string})
