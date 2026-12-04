(elle/epoch 22)
; audited: 2026-12-04
; A std/tls module built with a :profile connects and serves under it.
; docs/stdlib/tls.md

;; `plugin/tls` tries the running binary's build profile first, then the other.
(def [ok? tls-plugin] (protect (import "plugin/tls")))

(unless ok?
  (error (struct :error :gated
                 :reason "elle-tls plugin not built (run: cargo build -p elle-tls)")))

(def tls ((import "std/tls") tls-plugin :profile :cnsa2))

(defn loopback [server-config client-opts]
  "Run one handshake over a loopback socket, the server under server-config
   and the client through tls with client-opts. Returns [ok? value]: the
   client's negotiated struct, or the error that ended its handshake."
  (let* [listener (tcp/listen "127.0.0.1" 0)
         parts (string/split (port/path listener) ":")
         port-num (parse-int (get parts (- (length parts) 1)))
         server (ev/spawn (fn []
                            (protect (tls:close
                                       (tls:accept listener server-config)))))
         result (protect (let [conn (tls:connect "127.0.0.1" port-num
                                      client-opts)]
                           (defer
                             (tls:close conn)
                             (tls:negotiated conn))))]
    (ev/join server)
    (port/close listener)
    result))

(def scratch (file/mktempdir))
(def cert-path (path/join scratch "cert.pem"))
(def key-path (path/join scratch "key.pem"))
(def gen
  (subprocess/system "openssl"
                     ["req" "-x509" "-newkey" "rsa:2048" "-keyout" key-path
                      "-out" cert-path "-days" "1" "-nodes" "-subj"
                      "/CN=localhost"]))

(if (not (= gen:exit 0))
  (println "tls profile: SKIPPED (openssl not available)")
  (begin
    ;; Both ends take the module's profile, so they agree ML-KEM-1024. A
    ;; module that dropped the profile would agree X25519MLKEM768.
    (let [[ok? agreed] (loopback (tls:server-config cert-path key-path)
                                 {:no-verify true})]
      (assert ok?
              (string "tls profile: two :cnsa2 ends must connect, got "
                      (string agreed)))
      (assert (= agreed:key-exchange "MLKEM1024")
              (string "tls profile: expected MLKEM1024, got "
                      (string agreed:key-exchange))))

    ;; A call's :profile overrides the module's. A :default server does not
    ;; accept ML-KEM-1024 alone, so the module's :cnsa2 client is refused.
    (let [[ok? err] (loopback (tls:server-config cert-path key-path
                                {:profile :default}) {:no-verify true})]
      (assert (not ok?)
              "tls profile: a :cnsa2 client must not reach a :default server")
      (assert (= (get err :error) :tls-error)
              (string "tls profile: the refusal is :tls-error, got "
                      (string (get err :error)))))

    ;; The same override on the client: a :default client offers no
    ;; ML-KEM-1024 share, and the module's :cnsa2 server refuses it.
    (let [[ok? err] (loopback (tls:server-config cert-path key-path)
                              {:no-verify true :profile :default})]
      (assert (not ok?)
              "tls profile: a :default client must not reach a :cnsa2 server")
      (assert (= (get err :error) :tls-error)
              (string "tls profile: the refusal is :tls-error, got "
                      (string (get err :error)))))
    (println "tls profile: PASSED")))

(file/delete-dir-all scratch)
