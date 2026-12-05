(elle/epoch 22)
; audited: 2026-12-05
; A port that is no terminal answers false to port/tty?, refuses its size and its modes, and has nothing to reset.
; docs/io/tty.md
;
; A build that runs this file may have no terminal, so the terminal's own side
; runs on a pseudo-terminal in tests/integration/tty.rs. The counter-factual
; here: a port/tty? that answered true for any port with a descriptor passes
; that file and fails the first assertion below.

(defn refused [thunk]
  "The error keyword `thunk` signals, or nil when it answers."
  (let [[ok? err] (protect (thunk))]
    (if ok? nil (get err :error))))

(with-temp-dir dir
  (let [p (port/open (path/join dir "plain.txt") :write)]
    (assert (not (port/tty? p)) "a file is no terminal")
    (assert (= :io-error (refused (fn [] (port/tty-size p))))
            "a file has no size")
    (assert (= :io-error (refused (fn [] (port/set-options p :echo false))))
            "a file has no echo to stop")
    (assert (= :io-error (refused (fn [] (port/set-options p :canonical false))))
            "a file has no line editing to stop")
    (assert (= :type-error (refused (fn [] (port/set-options p :echo 1))))
            "a mode is a boolean")
    (assert (nil? (port/set-options p :timeout 1))
            "a :timeout needs no terminal")
    (assert (nil? (port/tty-reset p))
            "a port that kept nothing puts nothing back")
    (port/close p)
    (assert (not (port/tty? p)) "a closed port has no descriptor")
    (assert (= :io-error (refused (fn [] (port/tty-size p)))) "nor a size")))

(let [child (subprocess/exec "/bin/sh" ["-c" "exit 0"])]
  (assert (not (port/tty? (get child :stdout))) "a pipe is no terminal")
  (subprocess/wait child))

(each prim [port/tty? port/tty-size port/tty-reset]
  (assert (= :type-error (refused (fn [] (prim 42)))) "each takes a port"))
