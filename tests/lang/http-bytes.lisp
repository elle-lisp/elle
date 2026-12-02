(elle/epoch 22)
; audited: 2026-12-02
; An HTTP body arrives as the immutable bytes that were sent, binary or not, in a response and in a request.
; docs/stdlib/http.md
;
; The body below is no valid UTF-8. The counter-factual decoded every body it
; read as UTF-8, so this one raised :encoding-error before the caller saw it.
; Sending it failed as well, because Content-Length counted a string.

(def http ((import "std/http")))

(def png (bytes 137 80 78 71 13 10 26 10 0 255 254 128))

(defn listen []
  "A loopback listener and its URL."
  (let* [listener (tcp/listen "127.0.0.1" 0)
         parts (string/split (port/path listener) ":")]
    [listener (string "http://127.0.0.1:" (get parts (- (length parts) 1)) "/")]))

(defn serve-once [head body]
  "Answer one request with the string HEAD, then the bytes BODY, and close the
  connection. Returns the URL to fetch."
  (let [[listener url] (listen)]
    (ev/spawn (fn []
                (let [conn (tcp/accept listener)]
                  (forever
                    (let [line (port/read-line conn)]
                      (when (or (nil? line) (empty? (string/trim line))) (break))))
                  (port/write conn head)
                  (port/write conn body)
                  (port/close conn)
                  (port/close listener))))
    url))

(let [resp (http:get (serve-once (string
                                   "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\n"
                                   "Content-Length: 12\r\n\r\n") png))]
  (assert (= resp:body png) "a binary body by Content-Length")
  (assert (not (mutable? resp:body))
          "the body is immutable, so http:text decodes it in place"))

(let [resp (http:get (serve-once "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n"
                                 (concat (bytes "5\r\n") (slice png 0 5)
                                   (bytes "\r\n7\r\n") (slice png 5)
                                   (bytes "\r\n0\r\n\r\n"))))]
  (assert (= resp:body png) "a binary body in two chunks"))

(let [resp (http:get (serve-once "HTTP/1.0 200 OK\r\n\r\n" png))]
  (assert (= resp:body png) "a binary body to the close"))

(let [resp (http:get (serve-once "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n"
                                 (bytes "hi")))]
  (assert (= resp:body (bytes "hi")) "a text body is bytes as well"))

; A bytes body sent both ways: the client posts it, and the handler sends back
; the bytes it read.
(let* [[listener url] (listen)
       seen @[]]
  (ev/spawn (fn []
              (http:serve listener
                          (fn [req]
                            (push seen req:body)
                            (http:respond 200 req:body
                              :headers {:content-type "application/octet-stream"})))))
  (let [resp (http:post url png
                        :headers {:content-type "application/octet-stream"})]
    (assert (= (get seen 0) png) "the handler reads the bytes the client posted")
    (assert (= resp:status 200) "echo: status")
    (assert (= (get resp:headers :content-length) "12")
            "Content-Length counts the bytes")
    (assert (= resp:body png) "the client reads the bytes the handler sent"))
  (port/close listener))
