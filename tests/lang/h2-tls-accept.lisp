(elle/epoch 22)
; audited: 2026-12-01
; An h2 server with :tls-config accepts each connection once, so every TLS client in turn gets its handshake.
; docs/stdlib/http2/overview.md
;
; The counter-factual accepted a TCP connection, then let tls:accept take the
; next one from the listener. The first was never read or closed, so its
; client waited for a handshake that never came, and every other client hung.
; Each client below runs under a deadline, so that hang fails the file.

(def [plugin? tls-plugin] (protect (import "plugin/tls")))
(unless plugin? (error {:error :gated :reason "elle-tls plugin not built"}))

(def tls ((import "std/tls") tls-plugin))
(def http2 ((import "std/http2") :tls tls))

(def preface (bytes "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"))
(def empty-settings (bytes 0 0 0 4 0 0 0 0 0))

(defn first-frame-type [port]
  "Connect as a TLS client, send the client preface and an empty SETTINGS
  frame, and answer the type of the first frame the server sends."
  (let [conn (tls:connect "127.0.0.1" port {:no-verify true})]
    (defer
      (protect (tls:close conn))
      (tls:write conn (concat preface empty-settings))
      (def @got (bytes))
      (while (< (length got) 4)
        (let [more (tls:read conn 9)]
          (when (nil? more) (error {:error :eof :message "server closed"}))
          (assign got (concat got more))))
      (get got 3))))

(with-temp-dir dir
  (let* [cert (path/join dir "cert.pem")
         key (path/join dir "key.pem")
         made (subprocess/system "openssl"
                                 ["req" "-x509" "-newkey" "rsa:2048" "-keyout"
                                  key "-out" cert "-days" "1" "-nodes" "-subj"
                                  "/CN=localhost"])]
    (unless (= made:exit 0)
      (error {:error :gated :reason "openssl not available"}))
    (let* [config (tls:server-config cert key)
           listener (tcp/listen "127.0.0.1" 0)
           parts (string/split (port/path listener) ":")
           port (parse-int (get parts (- (length parts) 1)))
           server (ev/spawn (fn []
                              (protect (http2:serve listener
                                         (fn [req] {:status 200 :body "ok"})
                                         :tls-config config))))]
      (defer
        (begin
          (protect (port/close listener))
          (protect (ev/abort server)))
        (each client [1 2]
          ; ev/timeout answers nil when the deadline passes.
          (let [[ok? got] (protect (ev/timeout 10
                                     (fn [] (first-frame-type port))))]
            (assert ok? (string "TLS client " client " raised: " got))
            (assert (= got 4)
                    (string "TLS client " client
                            " completes its handshake and reads the server's SETTINGS"))))))))
