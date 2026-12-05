(elle/epoch 22)
; audited: 2026-12-04
; Every library that takes a std/tls module passes a call's :tls-opts to tls:connect.
; docs/stdlib/tls.md

(defn stand-in-tls [& answers]
  "A tls module whose connect keeps each [host options] it gets. The nth
   connect reads the nth of answers; a connect past the last is refused."
  (def seen @[])
  (defn take [conn n]
    (let [unread conn:unread]
      (when (> (length unread) 0)
        (let [k (min n (length unread))]
          (put conn :unread (slice unread k))
          (slice unread 0 k)))))
  {:seen seen
   :connect (fn [host port & args]
              (push seen [host (get args 0)])
              (when (> (length seen) (length answers))
                (error {:error :stand-in :message "the stand-in refuses"}))
              @{:unread (bytes (get answers (dec (length seen))))})
   :read (fn [conn n] (take conn n))
   :write (fn [_ data] (length data))
   :close (fn [_] nil)})

(def opts {:ca-file "/corp/ca.pem" :client-cert "/me.pem" :client-key "/me.key"})

(defn check [what build call &opt expected]
  "Build a library with (build tls) over a stand-in tls, run (call lib),
   and assert that the first connect got expected, or opts."
  (let* [tls (stand-in-tls)
         lib (build tls)
         [ok? result] (protect (call lib))
         got (if (empty? tls:seen) :no-connect (get (first tls:seen) 1))]
    (assert (= got (or expected opts))
            (string what ": connect got " (string got) ", the call ended "
                    (string result)))))

;; The counter-factual: a library that drops :tls-opts calls tls:connect with
;; no options, and the connection verifies against the system roots alone.

;; ── std/http ────────────────────────────────────────────────────────

(defn http-over [tls]
  ((import "std/http") :tls tls))

(check "http:get" http-over (fn [h] (h:get "https://a.test/" :tls-opts opts)))
(check "http:post" http-over
       (fn [h] (h:post "https://a.test/" "body" :tls-opts opts)))
(check "http:request" http-over
       (fn [h] (h:request "PUT" "https://a.test/" :tls-opts opts)))
(check "http:connect" http-over
       (fn [h] (h:connect "https://a.test/" :tls-opts opts)))
(check "http:sse-get" http-over
       (fn [h]
         (fiber/resume (h:sse-get "https://a.test/" :reconnect false
                                  :tls-opts opts))))
(check "http:sse-post" http-over
       (fn [h] (fiber/resume (h:sse-post "https://a.test/" "{}" :tls-opts opts))))

;; A followed redirect opens its connection with the call's options too.
(let* [tls (stand-in-tls (concat "HTTP/1.1 302 Found\r\n"
                                 "Location: https://b.test/\r\n"
                                 "Content-Length: 0\r\n\r\n"))
       h (http-over tls)
       [ok? result] (protect (h:get "https://a.test/" :follow-redirects true
                                    :tls-opts opts))]
  (assert (= (freeze tls:seen) [["a.test" opts] ["b.test" opts]])
          (string "http redirect: connects " (string tls:seen) ", ended "
                  (string result))))

;; ── std/http2 ───────────────────────────────────────────────────────

(defn http2-over [tls]
  ((import "std/http2") :tls tls))

(def h2-opts (merge {:alpn ["h2" "http/1.1"]} opts))

(check "http2:connect" http2-over
       (fn [h] (h:connect "https://a.test/" :tls-opts opts)) h2-opts)
(check "http2:request" http2-over
       (fn [h] (h:request "GET" "https://a.test/" :tls-opts opts)) h2-opts)
(check "http2:get" http2-over (fn [h] (h:get "https://a.test/" :tls-opts opts))
       h2-opts)
(check "http2:post" http2-over
       (fn [h] (h:post "https://a.test/" "body" :tls-opts opts)) h2-opts)

;; A caller's :alpn replaces the h2 offer.
(check "http2 :alpn" http2-over
       (fn [h] (h:get "https://a.test/" :tls-opts {:alpn ["h2"]}))
       {:alpn ["h2"]})

;; ── std/irc and std/websocket ───────────────────────────────────────

(check "irc:connect" (fn [tls] ((import "std/irc") :tls tls))
       (fn [irc] (irc:connect "irc.test" 6697 :nick "n" :tls-opts opts)))

(check "ws:connect" (fn [tls] ((import "std/websocket") :tls tls))
       (fn [ws] (ws:connect "wss://a.test/" :tls-opts opts)))

;; ── std/aws ─────────────────────────────────────────────────────────

;; Signing runs before the connect, so stand-ins answer crypto and the clock:
;; sigv4 hex-encodes whatever bytes they return.
(def stand-in-crypto
  {:sha256 (fn [_] (bytes 0)) :hmac-sha256 (fn [_ _] (bytes 0))})
(def stand-in-clock
  {:timestamp (fn [] nil) :temporal/format (fn [_ _] "20261204T000000Z")})

(check "aws:request"
       (fn [tls]
         ((import "std/aws") :crypto stand-in-crypto :jiff stand-in-clock
                             :tls tls :creds {:access-key "A" :secret-key "S"}))
       (fn [aws]
         (aws:request "s3" "GET" "/" {:region "us-east-1" :tls-opts opts})))

(println "tls opts: PASSED")
