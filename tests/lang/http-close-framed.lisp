(elle/epoch 22)
; audited: 2026-12-02
; An HTTP client reads a response with no framing header to the close, and reads no body where the response has none.
; docs/stdlib/http.md
;
; Each scenario answers one request from a raw socket, so the response carries
; exactly the bytes written here. The counter-factual read every response with
; neither framing header as a nil body.

(def http ((import "std/http")))

(defn serve-once [reply]
  "Listen on a loopback port, answer one request with REPLY, then close the
  connection. Returns the URL to fetch."
  (let* [listener (tcp/listen "127.0.0.1" 0)
         parts (string/split (port/path listener) ":")
         port (parse-int (get parts (- (length parts) 1)))]
    (ev/spawn (fn []
                (let [conn (tcp/accept listener)]
                  (forever
                    (let [line (port/read-line conn)]
                      (when (or (nil? line) (empty? (string/trim line))) (break))))
                  (port/write conn reply)
                  (port/close conn)
                  (port/close listener))))
    (string "http://127.0.0.1:" port "/")))

; An HTTP/1.0 server and a CGI stream frame a response by closing.
(let [resp (http:get (serve-once "HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\nread to the close\r\n, line two"))]
  (assert (= resp:status 200) "a response framed by close: status")
  (assert (= resp:body (bytes "read to the close\r\n, line two"))
          "a response framed by close reads every byte up to the close"))

(let [resp (http:get (serve-once "HTTP/1.0 200 OK\r\n\r\n"))]
  (assert (= resp:body (bytes))
          "a response that closes at once has an empty body"))

; A status with no body ends at its headers. The bytes after them are not a
; body, so a client that read to the close would answer them.
(each status [204 304]
  (let [resp (http:get (serve-once (string "HTTP/1.1 " status
                                     " X\r\n\r\nnot a body")))]
    (assert (= resp:status status) (string status ": status"))
    (assert (nil? resp:body) (string "a " status " response has no body"))))

; A response to HEAD carries the Content-Length a GET would, and no body. The
; counter-factual waits for those bytes, and the close raises :unexpected-eof.
(let [resp (http:request "HEAD"
                         (serve-once "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n"))]
  (assert (= resp:status 200) "HEAD: status")
  (assert (nil? resp:body) "a response to HEAD has no body"))

; Framing headers still decide where a body ends.
(let [resp (http:get (serve-once "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi and more"))]
  (assert (= resp:body (bytes "hi")) "Content-Length still ends the body"))
