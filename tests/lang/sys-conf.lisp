(elle/epoch 22)
; audited: 2026-12-04
; sys/conf answers the clock-tick rate and the page size that /proc counts in.
; docs/subprocess.md

(def linux? (file/exists? "/proc/self/stat"))

(defn fields [text]
  "The whitespace-separated fields of TEXT, as an array."
  (filter (fn [s] (not (empty? s)))
          (string/split (string/replace (string/trim text) "\n" " ") " ")))

(defn spin [seconds]
  "Burn this thread's CPU until its own clock has advanced SECONDS."
  (let [t0 (clock/cpu)]
    (while (< (- (clock/cpu) t0) seconds) nil)))

; Both answer a positive integer, and a page is a power of two.
(let [hz (sys/conf :clock-ticks)
      page (sys/conf :page-size)]
  (assert (and (integer? hz) (> hz 0)) "sys/conf: clock ticks are a count")
  (assert (and (integer? page) (>= page 4096))
          "sys/conf: a page is 4 KiB or more")
  (assert (= 0 (bit/and page (- page 1))) "sys/conf: a page is a power of two"))

; The clock ticks convert /proc's CPU time into what sys/rusage reads. The
; counter-factual is a rate off by ten: this process's user time, after the
; spin, would read ten times too large or too small. The fields after the
; command name's last `)` start at field 3, so utime, field 14, is the 12th.
(when linux?
  (spin 0.3)
  (let [before (get (sys/rusage) :user-us)
        stat (file/read "/proc/self/stat")
        after (get (sys/rusage) :user-us)
        ticks (parse-int (get (fields (last (string/split stat ")"))) 11))
        hz (sys/conf :clock-ticks)
        us (/ (* ticks 1000000) hz)
        slack (/ 2000000 hz)]
    (assert (>= us (- before slack))
            "sys/conf: ticks convert to no less than rusage read")
    (assert (<= us (+ after slack)) "sys/conf: and to no more")))

; The page size converts /proc's resident pages into the KiB status reports.
; The counter-factual is a 16 KiB page on a 4 KiB system: four times too much.
(when linux?
  (let [pages (parse-int (get (fields (file/read "/proc/self/statm")) 1))
        status (file/read "/proc/self/status")
        line (first (filter (fn [l] (string/starts-with? l "VmRSS:"))
                            (string/split status "\n")))
        kb (parse-int (get (fields line) 1))
        from-pages (/ (* pages (sys/conf :page-size)) 1024)]
    (assert (< (abs (- from-pages kb)) (+ 64 (/ kb 20)))
            "sys/conf: resident pages convert to the KiB status reports")))

; A key sys/conf does not know is refused by name, and a non-keyword by type.
(let [[ok? err] (protect (sys/conf :nope))]
  (assert (not ok?) "sys/conf: an unknown key is refused")
  (assert (= (get err :error) :value-error) "sys/conf: as a value error"))
(let [[ok? err] (protect (sys/conf "clock-ticks"))]
  (assert (not ok?) "sys/conf: a string is refused")
  (assert (= (get err :error) :type-error) "sys/conf: as a type error"))
