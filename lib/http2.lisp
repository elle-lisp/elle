(elle/epoch 22)
; audited: 2026-12-05
;; HTTP/2 client and server, over TLS with ALPN or as cleartext h2c.
;; docs/stdlib/http2.md
;;
;; Plain h2c (cleartext):
;;   (def http2 ((import "std/http2")))
;;
;; h2 over TLS (requires TLS plugin):
;;   (def tls-plug (import "plugin/tls"))
;;   (def tls ((import "std/tls") tls-plug))
;;   (def http2 ((import "std/http2") :tls tls))
;;
;; Usage:
;;   (http2:get "https://example.com/")
;;   (def sess (http2:connect "https://example.com"))
;;   (http2:send sess "GET" "/" :headers [])
;;   (http2:close sess)

(fn [&named tls]

  ;; ── Import submodules ──────────────────────────────────────────────────

  (def huffman ((import "std/http2/huffman")))
  (def hpack ((import "std/http2/hpack") :huffman huffman))
  (def frame ((import "std/http2/frame")))
  (def stream ((import "std/http2/stream") :frame frame))
  (def transport ((import "std/http2/transport") :tls tls))
  (def session
    ((import "std/http2/session") :frame frame :stream stream :hpack hpack))
  (def reader
    ((import "std/http2/reader") :frame frame :stream stream :hpack hpack
                                 :session session))
  (def server
    ((import "std/http2/server") :hpack hpack :frame frame :stream stream
                                 :session session :reader reader :tls tls
                                 :transport transport))

  ;; ── Convenience aliases ────────────────────────────────────────────────

  (def C frame:constants)

  ;; ── URL parsing ────────────────────────────────────────────────────────

  (defn parse-url [url]
    "Parse an HTTP/2 URL. Supports http:// and https://."
    (let* [is-https (string/starts-with? url "https://")
           is-http (string/starts-with? url "http://")
           _ (when (not (or is-https is-http))
               (error {:error :h2-error
                       :reason :unsupported-scheme
                       :url url
                       :message "URL must start with http:// or https://"}))
           prefix-len (if is-https 8 7)
           scheme (if is-https "https" "http")
           default-port (if is-https 443 80)
           tail (slice url prefix-len)
           slash (string/find tail "/")
           auth (if (nil? slash) tail (slice tail 0 slash))
           path+query (if (nil? slash) "/" (slice tail slash))
           colon (string/find auth ":")
           host (if (nil? colon) auth (slice auth 0 colon))
           port (if (nil? colon)
                  default-port
                  (parse-int (slice auth (inc colon))))]
      (when (empty? host)
        (error {:error :h2-error
                :reason :empty-host
                :url url
                :message "empty host"}))
      (let* [q-pos (string/find path+query "?")
             path (if (nil? q-pos) path+query (slice path+query 0 q-pos))
             query (if (nil? q-pos) nil (slice path+query (inc q-pos)))]
        {:scheme scheme :host host :port port :path path :query query})))

  ;; ── Connection open ────────────────────────────────────────────────────

  (defn open-transport [url-parsed tls-opts]
    "Open a connection to the URL's host:port. An https one offers ALPN h2,
     then http/1.1, under tls-opts, so an :alpn in tls-opts replaces it."
    (if (= url-parsed:scheme "https")
      (begin
        (when (nil? tls)
          (error {:error :h2-error
                  :reason :tls-not-configured
                  :message "https requires :tls plugin passed to (import \"std/http2\")"}))
        (let* [alpn {:alpn ["h2" "http/1.1"]}
               conn (tls:connect url-parsed:host url-parsed:port
                                 (if (nil? tls-opts) alpn (merge alpn tls-opts)))]
          {:transport (transport:tls conn) :tls-conn conn}))
      {:transport (transport:tcp (tcp/connect url-parsed:host url-parsed:port))
       :tls-conn nil}))

  ;; ── Client: handshake ──────────────────────────────────────────────────

  (defn client-handshake [sess]
    "Send client connection preface and initial SETTINGS."
    (sess:transport:write C:client-preface)
    (let [[ftype flags sid payload] (frame:make-settings-frame
                                      (session:advertised-settings sess))]
      (frame:write-frame sess:transport ftype flags sid payload))
    (let [delta (- session:initial-window 65535)]
      (when (> delta 0)
        (let [[ftype flags sid payload] (frame:make-window-update-frame 0 delta)]
          (frame:write-frame sess:transport ftype flags sid payload))))
    (sess:transport:flush)
    (let [f (frame:read-frame sess:transport
                              (get sess:local-settings :max-frame-size))]
      (when (or (nil? f) (not (= f:type C:type-settings)))
        (error {:error :h2-error
                :reason :protocol-error
                :message "expected SETTINGS as first server frame"}))
      (session:apply-remote-settings sess f:payload)
      (let [[ftype flags sid payload] (frame:make-settings-ack)]
        (frame:write-frame sess:transport ftype flags sid payload))
      (sess:transport:flush)))

  ;; ── Client: connect ────────────────────────────────────────────────────

  (defn h2-connect [url &named transport host max-frame-size tls-opts]
    "Open an HTTP/2 session.
     `max-frame-size` is the SETTINGS_MAX_FRAME_SIZE the session advertises
     and the largest frame it reads: 256 KiB when nil, and an h2-error
     before any connection outside 16384..16777215.
     `tls-opts` is tls:connect's options for an https URL, merged over the
     ALPN offer."
    (let* [frame-limit (session:checked-max-frame-size max-frame-size)
           sess (if transport
                  (session:make-session transport (or host "localhost") false
                                        :max-frame-size frame-limit)
                  (let* [parsed (parse-url url)
                         {:transport t :tls-conn tc} (open-transport parsed
                                                       tls-opts)]
                    (session:make-session t parsed:host false
                      :scheme parsed:scheme :max-frame-size frame-limit)))]
      (client-handshake sess)
      (put sess :writer-fiber (ev/spawn (fn [] (session:writer-loop sess))))
      (put sess
           :reader-fiber (ev/spawn (fn []
                                     (reader:read-loop sess
                                       :on-headers (fn [sess s sid hdrs end?]
                                                     (put s :headers hdrs)
                                                     (when end?
                                                       (stream:transition s
                                                         :recv-end-stream))
                                                     (s:data-queue:put
                                                       {:type :headers
                                                        :headers hdrs
                                                        :end-stream end?})
                                                     (when end?
                                                       (del sess:streams sid)))
                                       :on-goaway (fn [sess payload]
                                                    (put sess
                                                      :goaway-recvd? true)
                                                    (put sess
                                                      :last-stream-id (bit/and
                                                                        (frame:read-u32
                                                                          payload
                                                                          0)
                                                                        0x7fffffff))
                                                    nil)))))
      sess))

  ;; ── Client: max concurrent streams check ──────────────────────────────

  (defn check-max-streams [sess]
    "§6.5.2: MUST NOT exceed peer's SETTINGS_MAX_CONCURRENT_STREAMS."
    (let [max-streams (get sess:remote-settings :max-concurrent-streams)
          active (length (keys sess:streams))]
      (when (>= active max-streams)
        (error {:error :h2-error
                :reason :max-concurrent-streams
                :active active
                :max max-streams
                :message "would exceed peer max-concurrent-streams"}))))

  ;; ── Client: send request ───────────────────────────────────────────────

  (defn send-request-frames [sess method path &named body headers]
    "Send HEADERS + DATA frames for a request. Returns [stream-id stream]."
    (when sess:closed?
      (error {:error :h2-error
              :reason :connection-closed
              :message "session is closed"}))
    (when sess:goaway-recvd?
      (error {:error :h2-error
              :reason :goaway-received
              :last-stream-id sess:last-stream-id
              :message "peer sent GOAWAY, refusing new streams"}))
    (check-max-streams sess)
    (let* [sid sess:next-stream-id
           _ (put sess :next-stream-id (+ sid 2))
           s (session:get-stream sess sid)
           authority sess:host
           pseudo [[":method" method] [":path" path]
                   [":scheme" (or sess:scheme "http")] [":authority" authority]]
           all-headers (if (nil? headers) pseudo (concat pseudo headers))
           has-body (and body (> (length body) 0))]
      (session:encode-and-send-headers sess sid all-headers (not has-body))
      (stream:transition s :send-headers)
      (if has-body
        (begin
          (let [body-bytes (if (string? body) (bytes body) body)]
            (session:send-data-with-flow-control sess sid s:flow body-bytes))
          (stream:transition s :send-end-stream))  ; HEADERS carried END_STREAM — transition now
        (stream:transition s :send-end-stream))
      [sid s]))

  (defn h2-send [sess method path &named body headers]
    "Send an HTTP/2 request. Returns response struct."
    (let* [[sid s] (send-request-frames sess method path :body body
                                        :headers headers)
           @resp-headers nil
           @resp-trailers nil
           @resp-body @[]
           @done false]
      (while (not done)
        (let [msg (s:data-queue:take)]
          ; A take on a closed, empty queue answers nil: h2-close closes
          ; every stream's queue on its way out.
          (when (nil? msg)
            (error {:error :h2-error
                    :reason :connection-closed
                    :stream-id sid
                    :message "session closed while the request waited"}))
          (match msg:type
            :headers
              (begin
                (if (nil? resp-headers)
                  (assign resp-headers msg:headers)
                  (assign resp-trailers msg:headers))
                (when msg:end-stream (assign done true)))
            :data
              (begin
                (push resp-body msg:data)
                (when msg:end-stream (assign done true)))
            :rst
              (error {:error :h2-error
                      :reason :stream-error
                      :stream-id sid
                      :code msg:code
                      :message (concat "stream reset: " (string msg:code))})
            :error (error msg:error)
            _ (assign done true))))
      (del sess:streams sid)
      (let* [status-pair (first (filter (fn [h] (= (get h 0) ":status"))
                                        resp-headers))
             status (if status-pair (parse-int (get status-pair 1)) 0)
             hdrs @{}
             trailers @{}]
        (each h in resp-headers
          (let [name (get h 0)
                value (get h 1)]
            (unless (string/starts-with? name ":")
              (put hdrs (keyword name) value))))
        (when resp-trailers
          (each h in resp-trailers
            (put trailers (keyword (get h 0)) (get h 1))))
        {:status status
         :headers (freeze hdrs)
         :trailers (freeze trailers)
         :body (if (empty? resp-body) (bytes) (apply concat (freeze resp-body)))})))

  (defn h2-send-raw [sess method path &named body headers]
    "Send request, return stream for caller to collect response."
    (let [[sid s] (send-request-frames sess method path :body body
                                       :headers headers)]
      s))

  ;; ── Client: one-shot API ───────────────────────────────────────────────

  (defn h2-close [sess &named grace]
    "Close an HTTP/2 session gracefully. Returns in bounded time however
     the peer behaves: the writer fiber gets `grace` seconds (5 by
     default) to flush GOAWAY, and is aborted when that runs out."
    (when (not sess:closed?)
      (put sess :closed? true)  ; Close all stream data-queues so reader unblocks from any full-queue wait
      (each sid in (keys sess:streams)
        (when-let [s (get sess:streams sid)] (protect (s:data-queue:close))))
      (session:send-goaway sess sess:last-stream-id C:err-no-error)
      (session:close-writer sess :grace grace)
      ; Abort reader before closing transport — the reader may have a pending
      ; read on the socket (started by fuel preemption or concurrent sub-fiber).
      ; Closing the fd while a read is in-flight causes partial-read errors.
      (when sess:reader-fiber
        (protect (ev/abort sess:reader-fiber))
        (ev/join-protected sess:reader-fiber))
      (protect (sess:transport:close)))
    nil)

  (defn h2-request [method url &named body headers tls-opts]
    "Send a one-shot HTTP/2 request. Opens and closes a session, passing
     tls-opts to http2:connect."
    (let [sess (h2-connect url :tls-opts tls-opts)]
      (defer
        (h2-close sess)
        (let* [parsed (parse-url url)
               path (if (nil? parsed:query)
                      parsed:path
                      (concat parsed:path "?" parsed:query))]
          (h2-send sess method path :body body :headers headers)))))

  (defn h2-get [url &named headers tls-opts]
    (h2-request "GET" url :headers headers :tls-opts tls-opts))

  (defn h2-post [url body &named headers tls-opts]
    (h2-request "POST" url :body body :headers headers :tls-opts tls-opts))

  ;; ── Client: bidi stream primitives ─────────────────────────────────

  (defn h2-open-stream [sess method path &named headers]
    "Open an h2 stream with HEADERS, no body, no END_STREAM.
     Returns [stream-id stream]. The stream is half-open (client can still send)."
    (when sess:closed?
      (error {:error :h2-error
              :reason :connection-closed
              :message "session is closed"}))
    (when sess:goaway-recvd?
      (error {:error :h2-error
              :reason :goaway-received
              :last-stream-id sess:last-stream-id
              :message "peer sent GOAWAY, refusing new streams"}))
    (check-max-streams sess)
    (let* [sid sess:next-stream-id
           _ (put sess :next-stream-id (+ sid 2))
           s (session:get-stream sess sid)
           authority sess:host
           pseudo [[":method" method] [":path" path]
                   [":scheme" (or sess:scheme "http")] [":authority" authority]]
           all-headers (if (nil? headers) pseudo (concat pseudo headers))]
      (session:encode-and-send-headers sess sid all-headers false)
      (stream:transition s :send-headers)
      [sid s]))

  (defn h2-stream-send [sess sid data]
    "Send a DATA frame on an open stream without ending it."
    (let [s (get sess:streams sid)]
      (session:send-data-with-flow-control sess sid s:flow data
        :end-stream false)))

  (defn h2-stream-end [sess sid]
    "Send an empty DATA frame with END_STREAM to half-close the client side."
    (let [s (get sess:streams sid)
          [ft fl si pl] (frame:make-data-frame sid (bytes) true)]
      (sess:write-queue:put [ft fl si pl])
      (stream:transition s :send-end-stream)))

  ;; ── Tests ──────────────────────────────────────────────────────────────

  (defn run-tests []  ; ── Submodule tests ──
    (huffman:test)
    (hpack:test)
    (frame:test)
    (stream:test)
    (session:test)
    (reader:test)
    (server:test)

    ; ── URL parsing ──
    (let [p (parse-url "https://example.com:8443/path?q=1")]
      (assert (= p:scheme "https") "url: scheme")
      (assert (= p:host "example.com") "url: host")
      (assert (= p:port 8443) "url: port")
      (assert (= p:path "/path") "url: path")
      (assert (= p:query "q=1") "url: query"))

    (let [p (parse-url "http://localhost/")]
      (assert (= p:scheme "http") "url: http scheme")
      (assert (= p:port 80) "url: default port"))

    ; ── Loopback test: client connect/send against a raw H2 server ──
    (let* [listener (tcp/listen "127.0.0.1" 0)
           listen-path (port/path listener)
           listen-port (parse-int (slice listen-path
                                    (+ 1 (string/find listen-path ":"))))
           server-fiber (ev/spawn (fn []
                                    (let* [tcp (tcp/accept listener)
                                           t (transport:tcp tcp)]
                                      (frame:read-exact t 24)
                                      (frame:read-frame t 16384)
                                      (let [[ft fl si pl] (frame:make-settings-frame
                                                            session:default-settings)]
                                        (frame:write-frame t ft fl si pl))
                                      (let [[ft fl si pl] (frame:make-settings-ack)]
                                        (frame:write-frame t ft fl si pl))
                                      (t:flush)
                                      (forever
                                        (let [[ok? f] (protect
                                                        (frame:read-frame t
                                                          16384))]
                                          (when (or (not ok?) (nil? f))
                                            (break nil))
                                          (cond
                                            (= f:type C:type-settings) nil
                                            (= f:type C:type-window-update) nil
                                            (= f:type C:type-goaway) (break nil)
                                            (= f:type C:type-headers)
                                              (let* [dec (hpack:make-decoder)
                                                     hdrs (hpack:decode dec
                                                            f:payload)
                                                     path-h (first
                                                              (filter
                                                                (fn [h]
                                                                  (= (get h 0)
                                                                    ":path"))
                                                                hdrs))
                                                     path (if path-h
                                                            (get path-h 1)
                                                            "/")
                                                     enc (hpack:make-encoder
                                                           :use-huffman false)
                                                     resp-hdr (hpack:encode enc
                                                                [[":status"
                                                                  "200"]])
                                                     [ft fl si pl] (frame:make-headers-frame
                                                                     f:stream-id
                                                                     resp-hdr
                                                                     false true)]
                                                (frame:write-frame t ft fl si pl)
                                                (let [[ft fl si pl] (frame:make-data-frame
                                                                      f:stream-id
                                                                      (bytes
                                                                        (concat
                                                                          "hello "
                                                                          path))
                                                                      true)]
                                                  (frame:write-frame t ft fl si
                                                    pl))
                                                (t:flush))
                                            true nil)))
                                      (protect (t:close)))))]
      (let* [url (concat "http://127.0.0.1:" (string listen-port))
             sess (h2-connect url)]
        (let [resp (h2-send sess "GET" "/test")]
          (assert (= resp:status 200) "loopback: status 200")
          (assert (= (string resp:body) "hello /test") "loopback: body"))
        (assert (= (length (keys sess:streams)) 0)
                "loopback: stream removed after response")
        (h2-close sess)))

    true)

  ;; ── Exports ────────────────────────────────────────────────────────────

  {:get h2-get
   :post h2-post
   :request h2-request
   :connect h2-connect
   :send h2-send
   :send-raw h2-send-raw
   :open-stream h2-open-stream
   :stream-send h2-stream-send
   :stream-end h2-stream-end
   :close h2-close
   :serve server:serve
   :serve-streaming server:serve-streaming
   :parse-url parse-url
   :test run-tests})
