(elle/epoch 22)
; audited: 2026-12-05
; subprocess/rusage on Linux — a live sample reads each count from its own
; field of /proc/PID/stat and /proc/PID/io, and an exited child answers nil.
; docs/subprocess.md

(def linux? (file/exists? "/proc/self/stat"))

(defn state-of [pid]
  "The state letter of process PID, the third field of its /proc/PID/stat.
   The command name, the second field, holds no space for the children here."
  (get (string/split (string (file/read (string "/proc/" pid "/stat"))) " ") 2))

; The shell discards 20 MB read from /dev/zero, and reaps a subshell that held
; 20 MB of its own. The trailing `:` keeps the shell from exec'ing `sleep`,
; which would reset the peak a sample reads.
(def busy-parent
  "head -c 20000000 /dev/zero > /dev/null; (x=$(head -c 20000000 /dev/zero | tr '\\000' a)); echo ready; sleep 30; :")

; The counter-factuals: the field after the minor faults counts the faults of
; reaped children, here some 5000 pages, and a reader that takes it for either
; fault count reads thousands. /proc/PID/io's rchar and wchar count every byte
; read and written, cached or not, here some 100000 blocks; read_bytes and
; write_bytes count storage alone, and /dev/zero and /dev/null are not storage.
(when linux?
  (let [parent (subprocess/exec "sh" ["-c" busy-parent])]
    (port/read-line (get parent :stdout))
    (let [u (subprocess/rusage parent)]
      (assert (< (get u :minor-faults) 2500)
              "subprocess/rusage: a sample's minor faults omit reaped children")
      (assert (< (get u :major-faults) 2500)
              "subprocess/rusage: and so do its major faults")
      (when (file/exists? "/proc/self/io")
        (assert (< (get u :blocks-in) 20000)
                "subprocess/rusage: blocks-in counts storage reads alone")
        (assert (< (get u :blocks-out) 20000)
                "subprocess/rusage: and blocks-out storage writes alone")))
    (subprocess/kill parent :sigkill)
    (subprocess/wait parent)))

; A child that has exited and that nothing has reaped holds no memory, so its
; /proc/PID/status has no peak to read, and the answer is nil. The
; counter-factual is a sampler that reads a missing peak as 0.
(when linux?
  (let [quick (subprocess/exec "true" [])
        pid (subprocess/pid quick)]
    (var tries 0)
    (while (and (< tries 200) (not (= (state-of pid) "Z")))
      (ev/sleep 0.05)
      (assign tries (+ tries 1)))
    (assert (= (state-of pid) "Z") "subprocess/rusage: the child is a zombie")
    (assert (nil? (subprocess/rusage quick))
            "subprocess/rusage: an exited, unreaped child answers nil")
    (subprocess/wait quick)))
