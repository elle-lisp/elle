(elle/epoch 22)
; audited: 2026-12-30
; A port on a terminal: its size, its echo and line editing, and what a reset and a close put back and throw away.
; docs/io/tty.md
;
; One fiber plays both ends. The kernel keeps what the user types until the port
; reads it, and what the port writes until the screen is read, so no step waits
; for a second thread. A mode is checked by what the terminal does with typing,
; because the termios struct has another layout on each platform.
;
; The trap: the last close of a slave waits, on macOS, for the screen to read its
; output. The test holds a slave descriptor of its own, and closes the master
; before it.

(def libc (ffi/native nil))
(ffi/defbind c-openpty libc "openpty" :int [:ptr :ptr :ptr :ptr :ptr])
(ffi/defbind c-poll libc "poll" :int [:ptr :ulong :int])
(ffi/defbind c-read libc "read" :ssize [:int :ptr :size])
(ffi/defbind c-write libc "write" :ssize [:int :string :size])
(ffi/defbind c-close libc "close" :int [:int])

(def winsize (ffi/struct [:u16 :u16 :u16 :u16]))
(def pollfd (ffi/struct [:i32 :i16 :i16]))
(def pollin 1)

(defn with-buffer [size body]
  "Call BODY with SIZE bytes of C memory, and free them after it."
  (let [buf (ffi/malloc size)]
    (defer
      (ffi/free buf)
      (body buf))))

(defn open-pty []
  "A new terminal of 24 rows and 80 columns: its two descriptors, and the slave's path."
  (with-buffer 512
               (fn [buf]
                 (let [slave (ptr/add buf 4)
                       size (ptr/add buf 8)
                       name (ptr/add buf 16)]
                   (ffi/write size winsize [24 80 640 480])
                   (assert (= 0 (c-openpty buf slave name nil size))
                           "openpty makes a terminal")
                   {:master (ffi/read buf :int)
                    :slave (ffi/read slave :int)
                    :path (ffi/string name)}))))

(defn next-output [master]
  "What the screen shows next, or nil when nothing new shows in five seconds."
  (with-buffer 256
               (fn [buf]
                 (ffi/write buf pollfd [master pollin 0])
                 (when (= 1 (c-poll buf 1 5000))
                   (ffi/string buf (c-read master buf 256))))))

(defn on-terminal [body]
  "Call BODY with the user of a new terminal and an open port on it. The user's
   :type sends a text from the keyboard in one write. Its :screen reads the
   screen until a word shows, and answers the text before the word."
  (let [pty (open-pty)
        master pty:master
        @unread ""
        p (port/open pty:path :read-write)]
    (defn type [text]
      (assert (= (length text) (c-write master text (length text)))
              "the keyboard takes every byte"))
    (defn screen [word]
      (while (not (string/contains? unread word))
        (let [output (next-output master)]
          (assert output (string "the screen shows " word " after " unread))
          (assign unread (string unread output))))
      (let [at (string/find unread word)
            before (slice unread 0 at)]
        (assign unread (slice unread (+ at (length word))))
        before))
    (defer
      (begin
        (port/close p)
        (c-close master)
        (c-close pty:slave))
      (body {:type type :screen screen :path pty:path} p))))

(defn echoes? [user p text]
  "Type the line TEXT, read it from P, and answer whether the screen showed it."
  (user:type (string text "\n"))
  (assert (= text (port/read-line p :timeout 5)) "the line typed")
  (port/write p "done\n")
  (string/contains? (user:screen "done") text))

(defn edits-lines? [user p]
  "Whether a read answers one line of two typed at once."
  (user:type "one\ntwo\n")
  (let [answer (port/read p 64 :timeout 5)]
    (if (= answer "one\n")
      (assert (= "two\n" (port/read p 64 :timeout 5))
              "the next read answers the next line")
      (assert (= answer "one\ntwo\n") "one read answers all that was typed"))
    (= answer "one\n")))

(eprintln "scenario: a terminal has the size its master set")
(on-terminal (fn [_ p]
               (assert (port/tty? p) "a pty slave is a terminal")
               (assert (= {:rows 24 :cols 80 :x-pixels 640 :y-pixels 480}
                          (port/tty-size p))
                       "the size is the one the master set")))

; The counter-factual: a screen that never showed typing passes the second
; assertion alone.
(eprintln "scenario: echo off shows nothing of what is typed")
(on-terminal (fn [user p]
               (assert (echoes? user p "shown") "a terminal starts with echo on")
               (port/set-options p :echo false)
               (assert (not (echoes? user p "secret")) "echo off shows nothing")
               (port/set-options p :echo true)
               (assert (echoes? user p "again") "echo on shows typing again")))

; The byte with no newline waits in the kernel when the mode changes. The
; counter-factual: a change that kept the modes answers no byte, and one made
; with TCSAFLUSH throws the byte away. Either way the second read times out.
(eprintln "scenario: canonical off hands a read the byte after the line")
(on-terminal (fn [user p]
               (user:type "line\nx")
               (assert (= "line" (port/read-line p :timeout 5))
                       "canonical input answers a line")
               (port/set-options p :canonical false)
               (assert (= "x" (port/read p 8 :timeout 5))
                       "the byte with no newline is input now")))

; "stale" waits in the kernel when the reset runs. The counter-factual: a reset
; that keeps the kernel's input answers "stalefresh".
(eprintln "scenario: a reset puts the modes back and drops unread input")
(on-terminal (fn [user p]
               (user:type "line\nstale")
               (assert (= "line" (port/read-line p :timeout 5))
                       "the line before the reset")
               (port/set-options p :echo false :canonical false)
               (port/tty-reset p)
               (user:type "fresh\n")
               (assert (= "fresh" (port/read-line p :timeout 5))
                       "the reset dropped the stale input")
               (assert (echoes? user p "shown") "the reset put echo back")
               (assert (edits-lines? user p) "the reset put line editing back")
               (assert (nil? (port/tty-reset p))
                       "a second reset has nothing to put back")))

; The read of "ab" takes "cd" with it, so the scheduler holds "cd" when the reset
; runs. The counter-factual: a reset that flushes the kernel alone answers
; "cdef".
(eprintln "scenario: a reset drops the bytes a read took past its line")
(on-terminal (fn [user p]
               (port/set-options p :echo false :canonical false)
               (user:type "ab\ncd")
               (assert (= "ab" (port/read-line p :timeout 5))
                       "the line before the reset")
               (port/tty-reset p)
               (user:type "ef\n")
               (assert (= "ef" (port/read-line p :timeout 5))
                       "the reset dropped the bytes read past the line")))

; A second port shows the terminal's modes once the first has closed.
(eprintln "scenario: a close puts the modes back")
(on-terminal (fn [user p]
               (port/set-options p :echo false :canonical false)
               (assert (not (echoes? user p "secret"))
                       "the open port stops echo")
               (assert (not (edits-lines? user p))
                       "the open port stops line editing")
               (port/close p)
               (let [q (port/open user:path :read-write)]
                 (defer
                   (port/close q)
                   (assert (echoes? user q "shown") "the close put echo back")
                   (assert (edits-lines? user q)
                           "the close put line editing back")))))

; The query a program sends to learn what the terminal draws.
(eprintln "scenario: a query unanswered ends at the port's timeout")
(on-terminal (fn [user p]
               (port/set-options p :echo false :canonical false :timeout 0.3)
               (port/write p "\x1b[c")
               (user:screen "\x1b[c")
               (let [[ok? err] (protect (port/read p 64))]
                 (assert (not ok?) "a terminal that does not answer")
                 (assert (= :timeout (get err :error))
                         "ends the read at the port's timeout"))
               (port/write p "\x1b[c")
               (user:screen "\x1b[c")
               (user:type "\x1b[?62;4c")
               (assert (= "\x1b[?62;4c" (port/read p 64 :timeout 5))
                       "the answer arrives as input")))
