(elle/epoch 22)
; audited: 2026-12-24
; http2:parse-url and ws:parse-url divide a URL alike, and each client asks for the path and the query.
; docs/stdlib/url.md
; docs/stdlib/http2.md
;
; The trap is a client that joins the path and the query wrong: its parser
; passes every case here, and only the request target shows the loss.

(def http2 ((import "std/http2")))

; ws:connect draws its key before it reads the status line, and computes the
; accept key after, so a server that refuses the upgrade needs no :hash.
(def ws
  ((import "std/websocket") :random {:csprng-bytes (fn [n]
                                                     (bytes
                                                       (string/repeat "k" n)))}))

(def clients
  [{:parse http2:parse-url :scheme "https" :kind :h2-error}
   {:parse ws:parse-url :scheme "wss" :kind :ws-error}])

(defn check-url [client rest host port path query]
  "Assert each field client's parser answers for rest under its TLS scheme,
   and that it answers no other."
  (let [url (string client:scheme "://" rest)]
    (assert (= (client:parse url)
               {:scheme client:scheme
                :host host
                :port port
                :path path
                :query query}) url)))

(defn check-refused [client url reason]
  "Assert that client's parser signals its own error kind for url, with reason."
  (let [[ok? err] (protect (client:parse url))]
    (assert (not ok?) (string url " is refused"))
    (assert (= err:error client:kind) (string url " signals the client's kind"))
    (assert (= err:reason reason) (string url " names the reason"))
    (assert (= err:url url) (string url " is in the error"))))

(each client in clients
  ; ── The path and the query ──
  (check-url client "example.com" "example.com" 443 "/" nil)
  (check-url client "example.com:8443/a/b?q=1" "example.com" 8443 "/a/b" "q=1")
  (check-url client "example.com?q=1" "example.com" 443 "/" "q=1")
  (check-url client "example.com:8443?q=1" "example.com" 8443 "/" "q=1")
  (check-url client "example.com?next=/a/b" "example.com" 443 "/" "next=/a/b")
  (check-url client "example.com?at=1:2" "example.com" 443 "/" "at=1:2")
  (check-url client "example.com/a?b=1?c" "example.com" 443 "/a" "b=1?c")
  (check-url client "example.com/a%23b" "example.com" 443 "/a%23b" nil)

  ; ── Marks beside a delimiter ──
  ; The trap: U+0301 joins the delimiter before it and U+0600 the one after,
  ; so a cut that counts graphemes loses the mark with the delimiter.
  (check-url client "example.com/\u{301}a" "example.com" 443 "/\u{301}a" nil)
  (check-url client "example.com/a\u{600}?b=1" "example.com" 443 "/a\u{600}"
             "b=1")
  (check-url client "example.com/a?\u{301}b\u{600}" "example.com" 443 "/a"
             "\u{301}b\u{600}")

  ; ── The port ──
  (check-url client "example.com:0/" "example.com" 0 "/" nil)
  (check-url client "example.com:65535/" "example.com" 65535 "/" nil)
  (each port in [-1 65536 99999]
    (check-refused client (string client:scheme "://example.com:" port "/")
                   :bad-port))

  ; ── The host and the scheme ──
  (each rest in ["" "/a" "?q=1" ":8443/"]
    (check-refused client (string client:scheme "://" rest) :empty-host))
  (each url in ["" "example.com/a" client:scheme "ftp://example.com/"
                (string "example.com/?next=" client:scheme "://a")]
    (check-refused client url :unsupported-scheme)))

; ── Fragments ───────────────────────────────────────────────────────────
; HTTP/2 drops a fragment, and a WebSocket URL may not hold one (RFC 6455).

(let [[h2 wss] clients]
  (check-url h2 "example.com/a#section" "example.com" 443 "/a" nil)
  (check-url h2 "example.com/a?q=1#b?c#d" "example.com" 443 "/a" "q=1")
  (check-url h2 "example.com/a#b?q=1" "example.com" 443 "/a" nil)
  (check-url h2 "example.com#a/b:1" "example.com" 443 "/" nil)
  (check-url h2 "example.com/a\u{600}#\u{301}b" "example.com" 443 "/a\u{600}"
             nil)
  (each rest in ["example.com/a#section" "example.com#a" "example.com/a?q=1#"]
    (check-refused wss (string "wss://" rest) :fragment)))

; ── On the wire ─────────────────────────────────────────────────────────

(defn authority [listener]
  "The host and port listener is bound to, as a URL names them."
  (string "127.0.0.1:" (last (string/split (port/path listener) ":"))))

(let* [listener (tcp/listen "127.0.0.1" 0)
       server (ev/spawn (fn []
                          (protect (http2:serve listener
                                     (fn [req] {:status 200 :body req:path})))))]
  (defer
    (begin
      (port/close listener)
      (ev/abort server))
    (each [rest target] in [["/a?q=1#section" "/a?q=1"] ["?q=1" "/?q=1"]
                            ["/a#section" "/a"]]
      (let [resp (http2:get (string "http://" (authority listener) rest))]
        (assert (= (string resp:body) target)
                (string "http2:get asks for " target))))))

(defn ws-request-line [rest]
  "The request line ws:connect sends for rest, read by a server that then
   refuses the upgrade."
  (let* [listener (tcp/listen "127.0.0.1" 0)
         server (ev/spawn (fn []
                            (let* [conn (tcp/accept listener)
                                   line (port/read-line conn)]
                              (port/write conn
                                "HTTP/1.1 400 Bad Request\r\n\r\n")
                              (port/close conn)
                              (string/trim (string line)))))]
    (defer
      (port/close listener)
      (let [[ok? err] (protect (ws:connect
                                 (string "ws://" (authority listener) rest)))]
        (assert (not ok?) "the server refuses the upgrade")
        (assert (= err:reason :handshake-failed) "the client read the refusal"))
      (ev/join server))))

(each [rest target] in [["/chat?room=1" "/chat?room=1"] ["?room=1" "/?room=1"]
                        ["/chat" "/chat"]]
  (assert (= (ws-request-line rest) (string "GET " target " HTTP/1.1"))
          (string "ws:connect asks for " target)))

; A refused URL is refused before the client dials: nothing listens on port 1.
(let [[ok? err] (protect (ws:connect "ws://127.0.0.1:1/chat#section"))]
  (assert (not ok?) "ws:connect refuses a fragment")
  (assert (= err:reason :fragment) "ws:connect names the fragment"))
