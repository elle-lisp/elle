(elle/epoch 22)
; audited: 2026-12-23
; http:parse-url divides a URL and refuses a bad port, and each client asks for the path and the query.
; docs/stdlib/http.md
;
; The trap is the order of the cuts. A parser that looks for the first / or ?
; before it drops the fragment reads a path or a query out of the fragment.

(def http ((import "std/http")))

(defn check-url [url host port path query]
  "Assert each field http:parse-url answers for url, and that it answers no other."
  (assert (= (http:parse-url url)
             {:scheme "https" :host host :port port :path path :query query})
          url))

; ── Fragments ───────────────────────────────────────────────────────────

(check-url "https://example.com/path#section" "example.com" 443 "/path" nil)
(check-url "https://example.com/path?q=1#section" "example.com" 443 "/path"
           "q=1")
(check-url "https://example.com/path#" "example.com" 443 "/path" nil)

; A delimiter inside the fragment is fragment text.
(check-url "https://example.com/path#frag?x=1" "example.com" 443 "/path" nil)
(check-url "https://example.com/path?q=1#a?b#c" "example.com" 443 "/path" "q=1")

; A fragment with no path before it is no part of the host or the port.
(check-url "https://example.com#section" "example.com" 443 "/" nil)
(check-url "https://example.com#a/b" "example.com" 443 "/" nil)
(check-url "https://example.com#a:1" "example.com" 443 "/" nil)
(check-url "https://example.com:8443#section" "example.com" 8443 "/" nil)

; An escaped hash is path text.
(check-url "https://example.com/a%23b" "example.com" 443 "/a%23b" nil)

; ── A query with no path ────────────────────────────────────────────────

(check-url "https://example.com?q=1" "example.com" 443 "/" "q=1")
(check-url "https://example.com:8443?q=1" "example.com" 8443 "/" "q=1")
(check-url "https://example.com?q=1#section" "example.com" 443 "/" "q=1")

; A slash, a colon or a second ? inside the query is query text.
(check-url "https://example.com?next=/a/b" "example.com" 443 "/" "next=/a/b")
(check-url "https://example.com?at=1:2" "example.com" 443 "/" "at=1:2")
(check-url "https://example.com/path?a=1?b" "example.com" 443 "/path" "a=1?b")

; ── Errors ──────────────────────────────────────────────────────────────

(defn check-refused [url reason]
  "Assert that http:parse-url signals :http-error for url, with reason."
  (let [[ok? err] (protect (http:parse-url url))]
    (assert (not ok?) (string url " is refused"))
    (assert (= err:error :http-error) (string url " signals :http-error"))
    (assert (= err:reason reason) (string url " names the reason"))
    (assert (= err:url url) (string url " is in the error"))))

(check-refused "https://" :empty-host)
(check-refused "https://?q=1" :empty-host)
(check-refused "https://#section" :empty-host)

; The bounds of a port are 0 and 65535.
(check-url "https://example.com:0/" "example.com" 0 "/" nil)
(check-url "https://example.com:65535/" "example.com" 65535 "/" nil)
(check-refused "https://example.com:65536/" :bad-port)
(check-refused "https://example.com:99999/" :bad-port)
(check-refused "https://example.com:-1/" :bad-port)

; ── On the wire ─────────────────────────────────────────────────────────

(def listener (tcp/listen "127.0.0.1" 0))
(def base
  (string "http://127.0.0.1:" (last (string/split (port/path listener) ":"))))

(defn echo-target [req]
  "Answer the request target, as one event under /events, and send /moved to a
   Location with a fragment."
  (cond
    (= req:path "/moved")
      {:status 302
       :headers {:location "/there?q=1#section" :content-length "0"}
       :body ""}
    (string/starts-with? req:path "/events")
      (http:sse-response (fn [send] (send {:data req:path})))
    true (http:respond 200 req:path)))

(ev/spawn (fn [] (http:serve listener echo-target)))

(defn target-of [url & opts]
  "The request target the server read for a GET of url."
  (http:text (apply http:get url opts)))

(assert (= (target-of (string base "/path#section")) "/path")
        "the request target holds no fragment")
(assert (= (target-of (string base "/path#section") :query {:page 2})
           "/path?page=2") ":query joins the path, not the fragment")
(assert (= (target-of (string base "?q=1")) "/?q=1")
        "a query with no path is asked of /")
(assert (= (target-of (string base "/moved") :follow-redirects true)
           "/there?q=1") "a followed redirect sends no fragment")

; ── Server-sent events ──────────────────────────────────────────────────

(defn event-target [events]
  "The request target the server read for the stream events yields, which is
   drained so that its transport closes."
  (let [seen @[]]
    (each event in events
      (push seen event:data))
    (assert (= (length seen) 1) "the stream holds one event")
    (first seen)))

(each [rest target] in [["/events?token=1" "/events?token=1"]
                        ["/events?token=1#section" "/events?token=1"]
                        ["/events" "/events"]]
  (let [url (string base rest)]
    (assert (= (event-target (http:sse-get url :reconnect false)) target)
            (string "sse-get asks for " target))
    (assert (= (event-target (http:sse-post url "{}")) target)
            (string "sse-post asks for " target))))

(port/close listener)
