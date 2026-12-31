(elle/epoch 23)
; audited: 2026-12-30
; No call that opens a terminal by its path makes it the controlling terminal of a process that leads its session.
; docs/io/tty.md
;
; The kernel gives a controlling terminal only to a process that leads its
; session and has none. In any other process each open below takes nothing with
; or without O_NOCTTY. So each call runs in a child that starts a session. The
; first terminal a process takes stays its own, so each call has a child of its
; own too.
;
; The trap: Linux gives a terminal only to an open that reads, so the calls that
; only write pass there without O_NOCTTY.

(defn takes? [call]
  "Whether CALL, the source of a form that opens the terminal at `path`, makes it the controlling terminal of a new session's leader."
  (let [program (string "(begin
          (def libc (ffi/native nil))
          (ffi/defbind c-setsid libc \"setsid\" :int [])
          (ffi/defbind c-open libc \"open\" :int [:string :int])
          (ffi/defbind c-openpty libc \"openpty\" :int [:ptr :ptr :ptr :ptr :ptr])
          (defn controlled? []
            (let [[ok? tty] (protect (port/open \"/dev/tty\" :read))]
              (when ok? (port/close tty))
              ok?))
          (assert (> (c-setsid) 0) \"the child leads a new session\")
          (assert (not (controlled?)) \"a new session has no terminal\")
          (def buf (ffi/malloc 512))
          (def name (ptr/add buf 16))
          (assert (= 0 (c-openpty buf (ptr/add buf 4) name nil nil))
                  \"openpty makes a terminal\")
          (def path (ffi/string name))
          (assert (not (controlled?)) \"openpty takes no terminal\")
          "
                        call
                        "
          (println (if (controlled?) \"taken\" \"free\")))")
        child (subprocess/system (elle/executable) ["-e" program])
        answer (string/trim child:stdout)]
    (assert (or (= answer "taken") (= answer "free"))
            (string call " answers in the child: " child:stdout child:stderr))
    (= answer "taken")))

; The control: open(2) with O_RDWR alone. The counter-factual: a child that
; leads no session, or a /dev/tty that never opens, passes every call below.
(assert (takes? "(assert (>= (c-open path 2) 0) \"open(2) opens the terminal\")")
        "a plain open(2) takes the terminal")

(each mode [":read" ":write" ":append" ":read-write"]
  (each open ["port/open" "port/open-bytes"]
    (let [call (string "(def p (" open " path " mode "))")]
      (assert (not (takes? call)) (string call " takes no terminal")))))

; A sync refuses a terminal only after it has opened it.
(assert (not (takes? "(assert (not (first (protect (file/sync path)))) \"a sync refuses a terminal\")"))
        "file/sync takes no terminal")
