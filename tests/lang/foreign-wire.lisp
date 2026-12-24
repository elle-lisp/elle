(elle/epoch 22)
; audited: 2026-12-24
; Each library that writes a caller's text on a connection sends that text as it is.
; docs/strings.md
;
; The trap: `string` puts a joiner beside a value that starts with a mark, and
; the peer then reads a character nobody sent. U+0301 joins what stands before
; it, and U+0600 what stands after, so this value tests both of its sides.
; tests/lang/foreign-text.lisp holds the writers of a key, a path or a document.

(def odd "\u{301}a\u{600}")

; ── a stand-in connection ─────────────────────────────────────────────

(defn stand-in-tls [& answers]
  "A tls module whose nth connect reads the nth of ANSWERS. :sent holds the
   text written on each connection."
  (def sent @[])
  (defn take [conn n]
    (let [unread conn:unread]
      (unless (empty? unread)
        (let [k (min n (length unread))]
          (put conn :unread (slice unread k))
          (slice unread 0 k)))))
  {:sent sent
   :connect (fn [host port & _]
              (push sent (@bytes))
              @{:nth (dec (length sent))
                :unread (bytes (get answers (dec (length sent)) ""))})
   :read take
   :read-line (fn [conn]
                (when-let [nl (bytes/find conn:unread "\n")]
                  (string (take conn (inc nl)))))
   :write (fn [conn data] (append (get sent conn:nth) (bytes data)))
   :close (fn [_] nil)})

(defn sent-on [tls nth]
  "The text written on the NTH connection of TLS."
  (string (freeze (get tls:sent nth))))

(defn holds [text part what]
  (assert (bytes/find text part)
          (string what ": " (string/codepoints text) " lacks "
                  (string/codepoints part))))

(def empty-reply "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")

; ── std/http ──────────────────────────────────────────────────────────

(let* [tls (stand-in-tls empty-reply)
       http ((import "std/http") :tls tls)]
  (http:get "https://a.test/p\u{600}" :query odd :headers {:x-note odd})
  (holds (sent-on tls 0) "GET /p\u{600}?\u{301}a\u{600} HTTP/1.1\r\n"
         "http: the request line")
  (holds (sent-on tls 0) "\r\nX-Note: \u{301}a\u{600}\r\n" "http: a header"))

(let* [tls (stand-in-tls (string/fuse "HTTP/1.1 302 Found\r\nLocation: " odd
                                      "\r\nContent-Length: 0\r\n\r\n")
                         empty-reply)
       http ((import "std/http") :tls tls)]
  (http:get "https://a.test/" :follow-redirects true)
  (holds (sent-on tls 1) "GET /\u{301}a\u{600} HTTP/1.1\r\n"
         "http: the path of a redirect"))

(let [url ((import "std/http/url"))]
  (assert (= (url:merge-query "k=\u{600}" odd) "k=\u{600}&\u{301}a\u{600}")
          "http: a caller's query after the URL's"))

(let* [transport ((import "std/http/transport"))
       wire ((import "std/http/wire") :transport transport)
       written @[]
       t {:write (fn [data] (push written data))
          :read-line (fn [] "HTTP/1.1 200 Very \u{301}a\u{600} fine")}]
  (wire:write-status-line t 200 odd)
  (assert (= (freeze written) ["HTTP/1.1 200 \u{301}a\u{600}\r\n"])
          "http: the reason of a status line")
  (assert (= (get (wire:read-status-line t) :reason) "Very \u{301}a\u{600} fine")
          "http: a reason read back"))

; ── std/aws and std/websocket ─────────────────────────────────────────

(let* [tls (stand-in-tls empty-reply)
       crypto {:sha256 (fn [_] (bytes 0)) :hmac-sha256 (fn [_ _] (bytes 0))}
       clock {:timestamp (fn [] nil)
              :temporal/format (fn [_ _] "20261224T000000Z")}
       aws ((import "std/aws") :crypto crypto :jiff clock :tls tls
                               :creds {:access-key "A" :secret-key "S"})]
  (aws:request "s3" "GET" "/" {:region "r" :headers {:x-note odd}})
  (holds (sent-on tls 0) "\r\nX-Note: \u{301}a\u{600}\r\n" "aws: a header"))

(let* [tls (stand-in-tls)
       ws ((import "std/websocket") :tls tls
                                    :random {:csprng-bytes (fn [_] (bytes 0))})
       [ok? err] (protect (ws:connect "wss://a.test/p\u{600}"
                                      :headers [["X-Note" odd]]))]
  (assert (= err:reason :handshake-failed) "the stand-in answers no handshake")
  (holds (sent-on tls 0) "GET /p\u{600} HTTP/1.1\r\n" "ws: the request line")
  (holds (sent-on tls 0) "\r\nX-Note: \u{301}a\u{600}\r\n" "ws: a header"))

; ── std/irc ───────────────────────────────────────────────────────────

(let* [tls (stand-in-tls ":s 001 n :hi\r\n")
       irc ((import "std/irc") :tls tls)
       conn (irc:connect "irc.test" 6697 :nick "n")
       msg {:tags {:k odd :z "\r\n \u{301};"}
            :source {:nick odd :user odd :host odd}
            :command "PRIVMSG"
            :params [odd "\u{301} b"]}
       line (irc:format-message msg)]
  (conn:send "PRIVMSG" odd "\u{301} b")
  (holds (sent-on tls 0) "PRIVMSG \u{301}a\u{600} :\u{301} b\r\n"
         "irc: a line sent")
  (holds line "k=\u{301}a\u{600}" "irc: a tag")
  (holds line " :\u{301}a\u{600}!\u{301}a\u{600}@\u{301}a\u{600} PRIVMSG "
         "irc: a source")
  (holds line " PRIVMSG \u{301}a\u{600} :\u{301} b" "irc: the parameters")
  (assert (= (irc:parse-message line) msg)
          (string "irc: a message formatted reads back: "
                  (irc:parse-message line))))

(println "foreign-wire: ok")
