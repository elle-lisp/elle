(elle/epoch 22)
; audited: 2026-12-24
;; IRCv3 client: capability negotiation, SASL PLAIN and message tags, over plain TCP or TLS.
;; docs/stdlib/irc.md
;;
;; Usage:
;;   (def tls ((import "std/tls") (import "plugin/tls")))
;;   (def irc ((import "std/irc") :tls tls))
;;   (def conn (irc:connect "irc.libera.chat" 6697 :nick "ellebot"))
;;   (conn:send "JOIN" "#test")
;;   (conn:close)

(fn [&named tls]
  (def b64 ((import "std/base64")))

  ;; ── Constants ─────────────────────────────────────────────────────

  (def DEFAULT-PORT-PLAIN 6667)
  (def DEFAULT-PORT-TLS 6697)
  (def SOH (string (bytes 1)))

  (def DESIRED-CAPS
    ["multi-prefix" "server-time" "echo-message" "account-notify" "away-notify"
     "extended-join" "chghost" "userhost-in-names" "message-tags" "batch"
     "labeled-response"])

  ;; ── Text and separators ───────────────────────────────────────────
  ;; A message is bytes with separators in it, and a value can start with a
  ;; mark that joins the separator before it. So the reader cuts bytes, and the
  ;; writer adds no joiner (docs/strings.md).

  (defn after [prefix s]
    "S past PREFIX, or nil when S does not start with it."
    (when (string/starts-with? s prefix)
      (string (slice (bytes s) (string/size-of prefix)))))

  (defn cut [s separator]
    "The [before after] of the first SEPARATOR in S, or nil when it has none."
    (let* [raw (bytes s)
           at (bytes/find raw separator)]
      (when at
        [(string (slice raw 0 at))
         (string (slice raw (+ at (string/size-of separator))))])))

  (defn put-between [separator parts]
    "PARTS as one string, with SEPARATOR between each two."
    (string/fuse ...(interpose separator (->array parts))))

  ;; ── Tag escaping ──────────────────────────────────────────────────

  (defn escape-tag-value [s]
    "Escape an IRCv3 tag value per the message-tags spec.
     \\ -> \\\\ | ; -> \\: | space -> \\s | CR -> \\r | LF -> \\n"
    (let* [s (string/replace s "\\" "\\\\")
           s (string/replace s ";" "\\:")
           s (string/replace s " " "\\s")
           s (string/replace s "\r" "\\r")
           s (string/replace s "\n" "\\n")]
      s))

  ; What stands for each code point after a backslash. Any other stands for
  ; itself, a backslash among them.
  (def TAG-ESCAPES
    {0x3A 0x3B  ; a colon for a semicolon
     0x73 0x20  ; s for a space
     0x72 0x0D  ; r for a CR
     0x6E 0x0A})  ; n for an LF

  (defn unescape-tag-value [s]
    "Unescape an IRCv3 tag value in one scan. It reads code points, because a
     mark after an escape joins the escape's last letter."
    (def cps (string/codepoints s))
    (def result @[])
    (def @i 0)
    (while (< i (length cps))
      (let* [cp (get cps i)
             escaped (when (= cp 0x5C) (get cps (inc i) nil))]
        (push result (if escaped (get TAG-ESCAPES escaped escaped) cp))
        (assign i (+ i (if escaped 2 1)))))
    (string/from-codepoints (freeze result)))

  ;; ── Message parsing ───────────────────────────────────────────────

  (defn parse-tags [raw]
    "Parse IRCv3 tags string (without leading @) into a struct.
     'time=2024-01-01;msgid=abc;account' -> {:time '...' :msgid 'abc' :account true}"
    (def result @{})
    (each part in (string/split raw ";")
      (unless (empty? part)
        (let [[key value] (or (cut part "=") [part nil])]
          (put result (keyword key)
               (if (nil? value) true (unescape-tag-value value))))))
    (freeze result))

  (defn parse-source [raw]
    "Parse nick!user@host or servername into a struct.
     'nick!user@host.com' -> {:nick 'nick' :user 'user' :host 'host.com'}
     'irc.server.net'     -> {:server 'irc.server.net'}
     'justnick'           -> {:nick 'justnick' :user nil :host nil}"
    (let [parts (cut raw "!")]
      (cond
        parts
          (let* [[nick rest] parts
                 [user host] (or (cut rest "@") [rest nil])]
            {:nick nick :user user :host host})
        (string/contains? raw ".") {:server raw}
        {:nick raw :user nil :host nil})))

  (defn skip-spaces [s]
    "S past the spaces it starts with."
    (def @rest s)
    (while (string/starts-with? rest " ") (assign rest (after " " rest)))
    rest)

  (defn parse-params [s]
    "Parse IRC parameter string into an array of strings.
     Middle params are space-delimited. A param starting with : is trailing
     (contains the rest of the line as a single param)."
    (def params @[])
    (def @rest (skip-spaces s))
    (while (not (empty? rest))
      (let [trailing (after ":" rest)
            [param tail] (or (cut rest " ") [rest ""])]
        (push params (or trailing param))
        (assign rest (if trailing "" (skip-spaces tail)))))
    (freeze params))

  (defn marked-word [mark s]
    "The [word rest] of S when it starts with MARK and a space ends the word,
     with the spaces before the rest skipped. Otherwise nil."
    (when-let [tail (after mark s)]
      (when-let [parts (cut tail " ")]
        [(get parts 0) (skip-spaces (get parts 1))])))

  (defn parse-message [line]
    "Parse an IRC protocol line into {:tags :source :command :params}.
     Tags and source are nil if absent. Command is uppercased."
    (let* [[tags rest] (or (marked-word "@" line) [nil (skip-spaces line)])
           [source rest] (or (marked-word ":" rest) [nil rest])
           [command params] (or (cut rest " ") [rest ""])]
      {:tags (when tags (parse-tags tags))
       :source (when source (parse-source source))
       :command (string/upcase command)
       :params (parse-params params)}))

  ;; ── Message formatting ────────────────────────────────────────────

  (defn build-line [command params]
    "Build an IRC protocol line from command and params array.
     Last param is auto-prefixed with : if it contains spaces, starts
     with :, or is empty."
    (if (empty? params)
      command
      (let* [n (dec (length params))
             last-param (get params n)
             needs-colon (or (string/contains? last-param " ")
                             (string/starts-with? last-param ":")
                             (= last-param ""))]
        (put-between " "
                     [command ...(slice params 0 n)
                      (if needs-colon (string/fuse ":" last-param) last-param)]))))

  (defn format-tags [tags]
    "Format a tags struct to key1=val1;key2 string (without leading @)."
    (put-between ";"
                 (map (fn [[k v]]
                        (if (= v true)
                          (string k)
                          (string/fuse k "=" (escape-tag-value (string v)))))
                      (pairs tags))))

  (defn format-source [source]
    "Format a source struct to nick!user@host or servername string."
    (cond
      (get source :server) source:server
      (and source:user source:host)
        (string/fuse source:nick "!" source:user "@" source:host)
      source:user (string/fuse source:nick "!" source:user)
      source:nick))

  (defn format-message [msg]
    "Format a parsed message struct back to an IRC protocol line.
     Inverse of parse-message (modulo command case and optional : on trailing)."
    (def parts @[])
    (when msg:tags
      (push parts (string/fuse "@" (format-tags msg:tags))))
    (when msg:source
      (push parts (string/fuse ":" (format-source msg:source))))
    (push parts (build-line msg:command msg:params))
    (put-between " " parts))

  ;; ── CTCP ──────────────────────────────────────────────────────────

  (defn parse-ctcp [text]
    "Parse CTCP from message text. Returns {:command :text} or nil.
     CTCP messages are delimited by SOH (0x01) characters."
    (when (and (string/starts-with? text SOH) (string/ends-with? text SOH)
               (> (length text) 1))
      (let* [inner (slice text 1 (dec (length text)))
             [command rest] (or (cut inner " ") [inner nil])]
        {:command command :text rest})))

  ;; ── SASL ──────────────────────────────────────────────────────────

  (defn sasl-plain-payload [authcid password]
    "Build SASL PLAIN payload: base64(NUL + authcid + NUL + password)."
    (def buf (@bytes))
    (append buf (bytes 0))
    (append buf (bytes authcid))
    (append buf (bytes 0))
    (append buf (bytes password))
    (b64:encode (freeze buf)))

  ;; ── ISUPPORT ──────────────────────────────────────────────────────

  (defn parse-isupport [tokens]
    "Parse 005 ISUPPORT tokens into a struct.
     'CHANTYPES=#&' -> {:chantypes '#&'}. Tokens without = are ignored."
    (def result @{})
    (each token in tokens
      (when-let [parts (cut token "=")]
        (put result (keyword (string/downcase (get parts 0))) (get parts 1))))
    (freeze result))

  ;; ── Transport ─────────────────────────────────────────────────────

  (defn strip-crlf [s]
    "Strip trailing CRLF, LF, or CR from a line.
     CRLF is a single grapheme in Elle, so all cases strip one grapheme."
    (if (or (string/ends-with? s "\r\n") (string/ends-with? s "\n")
            (string/ends-with? s "\r"))
      (slice s 0 (dec (length s)))
      s))

  (defn make-transport [host port-num tls-opts]
    "Create a transport struct {:read-line :write :close} for host:port.
     Uses TLS if the tls module was provided to the constructor, with
     tls-opts as tls:connect's options."
    (if tls
      (let [conn (tls:connect host port-num tls-opts)]
        {:read-line (fn []
                      (let [line (tls:read-line conn)]
                        (when line (strip-crlf line))))
         :write (fn [data] (tls:write conn (string data "\r\n")))
         :close (fn [] (tls:close conn))})
      (let [port (tcp/connect host port-num)]
        {:read-line (fn [] (port/read-line port))
         :write (fn [data]
                  (port/write port (string data "\r\n"))
                  (port/flush port))
         :close (fn [] (port/close port))})))

  ;; ── Registration ──────────────────────────────────────────────────

  (defn register [transport nick username realname &named sasl]
    "Perform IRC connection registration with IRCv3 CAP negotiation.
     sasl: [authcid password] or nil. Returns registration result struct."
    (defn send [line]
      ((get transport :write) line))
    (defn recv []
      (let [line ((get transport :read-line))]
        (when line (parse-message line))))

    (send (build-line "CAP" ["LS" "302"]))
    (send (build-line "NICK" [nick]))
    (send (build-line "USER" [username "0" "*" realname]))

    (def @server-caps @[])
    (def @negotiated-caps ||)
    (def @current-nick nick)
    (def @nick-retries 3)
    (def @server-name nil)
    (def @isupport-map @{})
    (def @sasl-in-progress false)

    (defn handle-cap-ls [msg]
      (let* [has-more (and (>= (length msg:params) 4) (= (get msg:params 2) "*"))
             cap-str (if has-more (get msg:params 3) (get msg:params 2))]
        (each cap in (string/split cap-str " ")
          (when (> (length cap) 0)
            (let [eq (string/find cap "=")]
              (push server-caps (if eq (slice cap 0 eq) cap)))))
        (unless has-more
          (let* [offered (apply set (freeze server-caps))
                 desired (if sasl ["sasl" ...DESIRED-CAPS] DESIRED-CAPS)
                 to-req @[]]
            (each cap in desired
              (when (contains? offered cap) (push to-req cap)))
            (if (> (length to-req) 0)
              (send (build-line "CAP" ["REQ" (string/join (freeze to-req) " ")]))
              (send (build-line "CAP" ["END"])))))))

    (defn handle-cap-ack [msg]
      (let [acked (string/split (get msg:params (dec (length msg:params))) " ")]
        (assign
          negotiated-caps
          (apply set (filter (fn [s] (> (length s) 0)) acked))))
      (if (and sasl (contains? negotiated-caps "sasl"))
        (begin
          (send "AUTHENTICATE PLAIN")
          (assign sasl-in-progress true))
        (send (build-line "CAP" ["END"]))))

    (defn handle-cap [msg]
      (when (>= (length msg:params) 3)
        (match (get msg:params 1)
          "LS" (handle-cap-ls msg)
          "ACK" (handle-cap-ack msg)
          "NAK"
            (send (build-line "CAP" ["END"]))
          _ nil)))

    (defn handle-auth [msg]
      (when (and sasl-in-progress (= (get msg:params 0) "+"))
        (let [[authcid password] sasl]
          (send (build-line "AUTHENTICATE"
                            [(sasl-plain-payload authcid password)])))))

    (defn handle-nick-collision []
      (when (zero? nick-retries)
        (error {:error :irc-error
                :reason :nick-collision
                :nick current-nick
                :message "nick collision: retries exhausted"}))
      (assign current-nick (string/fuse current-nick "_"))
      (assign nick-retries (dec nick-retries))
      (send (build-line "NICK" [current-nick])))

    (defn handle-isupport [msg]
      (when (> (length msg:params) 2)
        (let [tokens (slice msg:params 1 (dec (length msg:params)))]
          (each [k v] in (pairs (parse-isupport [...tokens]))
            (put isupport-map k v)))))

    (forever
      (let [msg (recv)]
        (when (nil? msg)
          (error {:error :irc-error
                  :reason :connection-closed
                  :phase :registration
                  :message "connection closed during registration"}))
        (match msg:command
          "CAP" (handle-cap msg)
          "AUTHENTICATE" (handle-auth msg)
          "903"
            (begin
              (assign sasl-in-progress false)
              (send (build-line "CAP" ["END"])))
          "904"
            (error {:error :irc-error
                    :reason :sasl-failed
                    :message "SASL authentication failed"})
          "433" (handle-nick-collision)
          "004"
            (when (>= (length msg:params) 2)
              (assign server-name (get msg:params 1)))
          "005" (handle-isupport msg)
          "PING"
            (send (build-line "PONG" [(or (get msg:params 0) "")]))
          "001"
            (break {:nick current-nick
                    :caps negotiated-caps
                    :server (or server-name "unknown")
                    :isupport (freeze isupport-map)})
          _ nil))))

  ;; ── Connect ───────────────────────────────────────────────────────

  (defn irc/connect [host port &named nick @username @realname sasl tls-opts]
    "Connect to an IRC server and complete registration.
     Returns a connection struct with :messages, :send, :close, :nick,
     :caps, :server, :isupport.

     host:     server hostname
     port:     server port (6697 for TLS, 6667 for plain)
     :nick     nickname (required)
     :username ident username (default: nick)
     :realname real name (default: nick)
     :sasl     [authcid password] for SASL PLAIN auth
     :tls-opts tls:connect's options, when the module has :tls"
    (when (nil? nick)
      (error {:error :irc-error
              :reason :missing-param
              :param :nick
              :message "irc:connect requires :nick"}))
    (default username nick)
    (default realname nick)

    (let [transport (make-transport host port tls-opts)]
      (let [[ok? result] (protect (register transport nick username realname
                                    :sasl sasl))]
        (unless ok?
          (protect ((get transport :close)))
          (error result))

        (let* [write-fn (get transport :write)
               read-fn (get transport :read-line)
               close-fn (get transport :close)
               messages (fiber/new (fn []
                                     (forever
                                       (let [line (read-fn)]
                                         (when (nil? line) (break))
                                         (let [msg (parse-message line)]
                                           (if (= msg:command "PING")
                                             (write-fn
                                               (build-line "PONG"
                                                 [(or (get msg:params 0) "")]))
                                             (yield msg)))))) |:yield|)]
          {:messages messages
           :send (fn [command & params]
                   (write-fn (build-line command [...params])))
           :close (fn [& args]
                    (let [message (or (get args 0) "Leaving")]
                      (protect (write-fn (build-line "QUIT" [message])))
                      (close-fn)))
           :nick result:nick
           :caps result:caps
           :server result:server
           :isupport result:isupport}))))

  ;; ── Internal tests ────────────────────────────────────────────────

  (defn run-internal-tests []
    "Pure tests on parsing, formatting, tag escaping, SASL. No network."

    ;; ── Tag escaping ──

    (assert (= (escape-tag-value "hello world") "hello\\sworld") "escape: space")
    (assert (= (escape-tag-value "a;b") "a\\:b") "escape: semicolon")
    (assert (= (escape-tag-value "a\\b") "a\\\\b") "escape: backslash")
    (assert (= (escape-tag-value "plain") "plain") "escape: no special chars")

    (assert (= (unescape-tag-value "hello\\sworld") "hello world")
            "unescape: space")
    (assert (= (unescape-tag-value "a\\:b") "a;b") "unescape: semicolon")
    (assert (= (unescape-tag-value "a\\\\b") "a\\b") "unescape: backslash")
    (assert (= (unescape-tag-value "plain") "plain") "unescape: no escapes")

    ; Roundtrip
    (assert (= (unescape-tag-value (escape-tag-value "a;b c\\d\r\n"))
               "a;b c\\d\r\n") "tag escape roundtrip")

    ;; ── Tag parsing ──

    (let [tags (parse-tags "time=2024-01-01T00:00:00Z;msgid=abc123")]
      (assert (= tags:time "2024-01-01T00:00:00Z") "parse-tags: time")
      (assert (= tags:msgid "abc123") "parse-tags: msgid"))

    (let [tags (parse-tags "account")]
      (assert (= tags:account true) "parse-tags: valueless"))

    (let [tags (parse-tags "a=hello\\sworld;b=x\\:y")]
      (assert (= tags:a "hello world") "parse-tags: escaped space")
      (assert (= tags:b "x;y") "parse-tags: escaped semicolon"))

    ;; ── Source parsing ──

    (let [src (parse-source "nick!user@host.com")]
      (assert (= src:nick "nick") "parse-source: nick")
      (assert (= src:user "user") "parse-source: user")
      (assert (= src:host "host.com") "parse-source: host"))

    (let [src (parse-source "irc.server.net")]
      (assert (= src:server "irc.server.net") "parse-source: server"))

    (let [src (parse-source "justnick")]
      (assert (= src:nick "justnick") "parse-source: nick only")
      (assert (nil? src:user) "parse-source: nick only no user")
      (assert (nil? src:host) "parse-source: nick only no host"))

    ;; ── Message parsing ──

    (let [msg (parse-message "PING :token123")]
      (assert (= msg:command "PING") "parse PING command")
      (assert (= (get msg:params 0) "token123") "parse PING token")
      (assert (nil? msg:source) "parse PING no source")
      (assert (nil? msg:tags) "parse PING no tags"))

    (let [msg (parse-message ":nick!user@host PRIVMSG #channel :Hello world")]
      (assert (= msg:command "PRIVMSG") "parse PRIVMSG command")
      (assert (= msg:source:nick "nick") "parse PRIVMSG nick")
      (assert (= msg:source:user "user") "parse PRIVMSG user")
      (assert (= msg:source:host "host") "parse PRIVMSG host")
      (assert (= (get msg:params 0) "#channel") "parse PRIVMSG target")
      (assert (= (get msg:params 1) "Hello world") "parse PRIVMSG text"))

    (let [msg (parse-message "@time=2024-01-01T00:00:00Z :nick!u@h PRIVMSG #ch :hi")]
      (assert (= msg:tags:time "2024-01-01T00:00:00Z") "parse tagged: time")
      (assert (= msg:command "PRIVMSG") "parse tagged: command")
      (assert (= (get msg:params 1) "hi") "parse tagged: text"))

    ; Multiple middle params + trailing
    (let [msg (parse-message ":server 005 bot CHANTYPES=#& PREFIX=(ov)@+ :are supported")]
      (assert (= msg:command "005") "parse 005 command")
      (assert (= (get msg:params 0) "bot") "parse 005 target")
      (assert (= (get msg:params 1) "CHANTYPES=#&") "parse 005 chantypes")
      (assert (= (get msg:params 2) "PREFIX=(ov)@+") "parse 005 prefix")
      (assert (= (get msg:params 3) "are supported") "parse 005 trailing"))

    ; No params
    (let [msg (parse-message "QUIT")]
      (assert (= msg:command "QUIT") "parse no-param command")
      (assert (= (length msg:params) 0) "parse no-param empty"))

    ; Command only with trailing
    (let [msg (parse-message "ERROR :Closing Link")]
      (assert (= msg:command "ERROR") "parse ERROR command")
      (assert (= (get msg:params 0) "Closing Link") "parse ERROR text"))

    ;; ── Message formatting ──

    (assert (= (build-line "JOIN" ["#test"]) "JOIN #test") "format JOIN")
    (assert (= (build-line "PRIVMSG" ["#ch" "Hello world"])
               "PRIVMSG #ch :Hello world") "format PRIVMSG with trailing")
    (assert (= (build-line "NICK" ["bot"]) "NICK bot") "format NICK")
    (assert (= (build-line "QUIT" ["Bye bye"]) "QUIT :Bye bye")
            "format QUIT with spaces")
    (assert (= (build-line "PING" ["token"]) "PING token") "format PING")

    ; Format/parse structural roundtrip
    (let* [original ":nick!user@host PRIVMSG #channel :Hello world"
           parsed (parse-message original)
           formatted (format-message parsed)
           reparsed (parse-message formatted)]
      (assert (= reparsed:command parsed:command) "roundtrip: command")
      (assert (= (get reparsed:params 0) (get parsed:params 0))
              "roundtrip: target")
      (assert (= (get reparsed:params 1) (get parsed:params 1))
              "roundtrip: text")
      (assert (= reparsed:source:nick parsed:source:nick) "roundtrip: nick"))

    ;; ── CTCP ──

    (let [ctcp (parse-ctcp (string SOH "VERSION" SOH))]
      (assert (= ctcp:command "VERSION") "ctcp VERSION command")
      (assert (nil? ctcp:text) "ctcp VERSION no text"))

    (let [ctcp (parse-ctcp (string SOH "PING 12345" SOH))]
      (assert (= ctcp:command "PING") "ctcp PING command")
      (assert (= ctcp:text "12345") "ctcp PING text"))

    (let [ctcp (parse-ctcp (string SOH "ACTION waves" SOH))]
      (assert (= ctcp:command "ACTION") "ctcp ACTION command")
      (assert (= ctcp:text "waves") "ctcp ACTION text"))

    (assert (nil? (parse-ctcp "not ctcp")) "ctcp: plain text")
    (assert (nil? (parse-ctcp "")) "ctcp: empty string")

    ;; ── SASL ──

    (let* [payload (sasl-plain-payload "jilles" "sesame")
           decoded (b64:decode payload)]
      (assert (string? payload) "sasl payload is string")
      (assert (> (length payload) 0) "sasl payload nonempty")
      (assert (= (get decoded 0) 0) "sasl: leading NUL")
      (assert (= (string (slice decoded 1 7)) "jilles") "sasl: authcid")
      (assert (= (get decoded 7) 0) "sasl: middle NUL")
      (assert (= (string (slice decoded 8)) "sesame") "sasl: password"))

    ;; ── ISUPPORT ──

    (let [params (parse-isupport ["CHANTYPES=#&" "PREFIX=(ov)@+"
                                  "NETWORK=Libera"])]
      (assert (= params:chantypes "#&") "isupport: CHANTYPES")
      (assert (= params:prefix "(ov)@+") "isupport: PREFIX")
      (assert (= params:network "Libera") "isupport: NETWORK"))

    (let [params (parse-isupport ["CHANTYPES=#" "SAFELIST" "NETWORK=Test"])]
      (assert (= params:chantypes "#") "isupport: with value")
      (assert (nil? (get params :safelist)) "isupport: no-value skipped")
      (assert (= params:network "Test") "isupport: network"))

    ;; ── strip-crlf ──

    (assert (= (strip-crlf "hello\r\n") "hello") "strip-crlf: CRLF")
    (assert (= (strip-crlf "hello\n") "hello") "strip-crlf: LF")
    (assert (= (strip-crlf "hello\r") "hello") "strip-crlf: CR")
    (assert (= (strip-crlf "hello") "hello") "strip-crlf: none")

    true)

  ;; ── Exports ───────────────────────────────────────────────────────

  {:connect irc/connect
   :parse-message parse-message
   :format-message format-message
   :parse-tags parse-tags
   :parse-source parse-source
   :parse-ctcp parse-ctcp
   :test run-internal-tests})
