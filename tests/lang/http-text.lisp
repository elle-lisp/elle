(elle/epoch 22)
; audited: 2026-12-02
; http:text decodes a message's body by its Content-Type, and refuses a type that is not text.
; docs/stdlib/http.md
;
; Each message here is a struct shaped as a client or a handler receives one,
; so no test needs a socket.

(def http ((import "std/http")))

(defn message [content-type body]
  "A message with BODY, and CONTENT-TYPE as its Content-Type unless nil."
  {:headers (if content-type {:content-type content-type} {}) :body body})

(defn refusal [msg]
  "The error http:text signals for MSG, or nil when it decodes MSG."
  (let [[ok? err] (protect (http:text msg))]
    (if ok? nil err)))

; A text type decodes, with or without a charset.
(let [s (http:text (message "text/plain; charset=utf-8" (bytes "héllo")))]
  (assert (string? s) "http:text answers a string")
  (assert (= s "héllo") "a UTF-8 body decodes"))
(each type in ["text/plain" "text/html" "application/json"
               "application/problem+json" "image/svg+xml"
               "Text/HTML; Charset=\"UTF-8\""
               "application/json;charset=us-ascii"]
  (assert (= (http:text (message type (bytes "ok"))) "ok")
          (string type " decodes")))

; A binary type, or no type at all, is not text. The counter-factual decoded
; whatever arrived, and a PNG that happened to be valid UTF-8 came back as a
; string.
(each type in ["image/png" "application/octet-stream"
               "application/octet-stream; charset=utf-8" nil]
  (let [err (refusal (message type (bytes "ok")))]
    (assert err (string type " is refused"))
    (assert (= err:error :http-error) (string type ": :http-error"))
    (assert (= err:reason :not-text) (string type ": :not-text"))))

; A charset other than UTF-8 or its ASCII subset is refused by name.
(let [err (refusal (message "text/plain; charset=iso-8859-1" (bytes "ok")))]
  (assert err "iso-8859-1 is refused")
  (assert (= err:reason :unsupported-charset) ":unsupported-charset")
  (assert (= err:charset "iso-8859-1") "the error names the charset"))

; A text type whose bytes are not UTF-8 raises the decoder's own error.
(let [err (refusal (message "text/plain" (bytes 255)))]
  (assert err "bytes that are not UTF-8 are refused")
  (assert (= err:error :encoding-error) ":encoding-error"))

; A message with no body has no text, whatever its type says.
(assert (nil? (http:text (message nil nil))) "no body, no text")
(assert (nil? (http:text (message "text/plain" nil))) "a HEAD reply has no text")

; A response built to send decodes as well, so a handler's test can read one.
(assert (= (http:text (http:respond 200 "hi")) "hi")
        "http:respond's text/plain string body")
