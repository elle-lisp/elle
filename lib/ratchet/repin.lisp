(elle/epoch 14)
# audited: 2026-11-29
## lib/ratchet/repin.lisp — moving a ledger to what a run read: one bound token
## replaced inside its row's brackets, and one row placed in order per adopted reading.
## docs/ratchet.md
##
## Loaded by the runner for `elle-rig test --repin`. The rewrite is over the
## file's text, so a comment above a row and the wrapping `elle fmt` gave it
## survive.

(fn [& opts]
  (def led ((import "std/ratchet/ledger")))

  # ── numbers ───────────────────────────────────────────────────────
  (defn floor-of [y]
    (let [t (math/trunc y)]
      (if (< y t) (- t 1.0) t)))

  (defn round-of [y]
    (if (< y 0.0)
      (- 0.0 (math/trunc (+ (- 0.0 y) 0.5)))
      (math/trunc (+ y 0.5))))

  (defn write-number [value half]
    "A bound as a row writes it: a count — an exact integral reading — as its
     integer, and a rate to three significant figures."
    (let [v (float value)]
      (cond
        (= v 0.0) "0"
        (and (= (float half) 0.0) (= v (float (int v)))) (string (int v))
        true
          (let [e (floor-of (math/log10 (abs v)))]
            (if (>= e 2.0)
              (let [scale (math/pow 10.0 (- e 2.0))]
                (led:plain (* (round-of (/ v scale)) scale)))
              (let [scale (math/pow 10.0 (- 2.0 e))]
                (led:plain (/ (round-of (* v scale)) scale))))))))

  (defn quote-string [s]
    "S as the string literal a row writes it as."
    (string "\"" (string/replace (string/replace s "\\" "\\\\") "\"" "\\\"")
            "\""))

  # ── the scanner ───────────────────────────────────────────────────
  # A ledger file holds string literals, keywords, numbers, brackets, the
  # header list, and comments to the end of a line. A row is one top-level
  # bracket form, and its tokens are what the rewrite reads and replaces.
  (defn string-end [text i]
    "The index past the closing quote of the string literal opening at I."
    (let [n (length text)
          @j (+ i 1)
          @done false]
      (while (and (not done) (< j n))
        (let [c (get text j)]
          (cond
            (= c "\\") (assign j (+ j 2))
            (= c "\"")
              (begin
                (assign j (+ j 1))
                (assign done true))
            true (assign j (+ j 1)))))
      j))

  (defn blank? [c]
    (or (= c " ") (= c "\n") (= c "\t") (= c "\r")))

  (defn delimiter? [c]
    (or (nil? c) (blank? c) (= c "[") (= c "]") (= c "(") (= c ")") (= c "\"")
        (= c "#")))

  (defn atom-end [text i]
    "The index past the keyword, number or symbol starting at I."
    (let [@j (+ i 1)]
      (while (not (delimiter? (get text j))) (assign j (+ j 1)))
      j))

  (defn line-end [text i]
    (let [e (string/find text "\n" i)]
      (if e e (length text))))

  (defn rows-in [text]
    "Every top-level bracket form in TEXT as {:start :end :tokens}, each token
     {:start :end :text}. The header list and every comment are skipped."
    (let [n (length text)
          @i 0
          @depth 0
          @row nil
          @out @[]]
      (while (< i n)
        (let [c (get text i)]
          (cond
            (= c "#") (assign i (line-end text i))
            (= c "\"")
              (let [e (string-end text i)]
                (when row
                  (push (get row :tokens)
                        {:start i :end e :text (slice text i e)}))
                (assign i e))
            (= c "[")
              (begin
                (when (and (= depth 0) (nil? row))
                  (assign row @{:start i :tokens @[]}))
                (assign depth (+ depth 1))
                (assign i (+ i 1)))
            (= c "]")
              (begin
                (assign depth (- depth 1))
                (when (and (= depth 0) row)
                  (put row :end (+ i 1))
                  (push out row)
                  (assign row nil))
                (assign i (+ i 1)))
            (= c "(")
              (begin
                (assign depth (+ depth 1))
                (assign i (+ i 1)))
            (= c ")")
              (begin
                (assign depth (- depth 1))
                (assign i (+ i 1)))
            (blank? c) (assign i (+ i 1))
            true
              (let [e (atom-end text i)]
                (when row
                  (push (get row :tokens)
                        {:start i :end e :text (slice text i e)}))
                (assign i e)))))
      out))

  (defn names? [token subject]
    "Does the string-literal TOKEN read as SUBJECT?"
    (and (string/starts-with? (get token :text) "\"")
         (= (first (read-all (get token :text))) subject)))

  (defn build-of [tokens]
    "The build a row's tokens name after :build, or nil for a row with none."
    (let [@i 0
          @found nil]
      (while (< (+ i 1) (length tokens))
        (when (and (nil? found) (= (get (get tokens i) :text) ":build")
                   (string/starts-with? (get (get tokens (+ i 1)) :text) "\""))
          (assign found (first (read-all (get (get tokens (+ i 1)) :text)))))
        (assign i (+ i 1)))
      found))

  (defn find-row [text subject axis build]
    "The row for SUBJECT on AXIS in TEXT that belongs to BUILD — nil for the
     row with no :build — or nil when there is none."
    (let [want-axis (string ":" (string axis))
          hits (filter (fn [row]
                         (let [ts (get row :tokens)]
                           (and (>= (length ts) 3) (names? (get ts 0) subject)
                                (= (get (get ts 1) :text) want-axis)
                                (= (build-of ts) build)))) (rows-in text))]
      (if (empty? hits) nil (first hits))))

  # ── the rewrite ───────────────────────────────────────────────────
  (defn move [text subject axis token build]
    "TEXT with the bound of SUBJECT's row on AXIS for BUILD replaced by
     TOKEN, or nil when no row is there. The bound is the third token of a
     pin and the fourth of a :floor or :ceiling row."
    (let [row (find-row text subject axis build)]
      (if (nil? row)
        nil
        (let [ts (get row :tokens)
              third (get ts 2)
              bound (if (or (= (get third :text) ":floor")
                            (= (get third :text) ":ceiling"))
                      (get ts 3)
                      third)]
          (string (slice text 0 (get bound :start)) token
                  (slice text (get bound :end) (length text)))))))

  (defn key-of [row]
    "A row's place in order: its subject, a tab, then its axis as written."
    (let [ts (get row :tokens)]
      (string (first (read-all (get (get ts 0) :text))) "\t"
              (get (get ts 1) :text))))

  (defn line-start [text i]
    "The index where the line that holds I starts."
    (let [@j i]
      (while (and (> j 0) (not (= (get text (- j 1)) "\n"))) (assign j (- j 1)))
      j))

  (defn adopt [text row-text subject axis]
    "TEXT with ROW-TEXT on a line of its own, in order: after the row whose
     key sorts last before SUBJECT's and AXIS's, or else above the first row
     and the comment lines over it, which are that row's (docs/ratchet.md)."
    (let [want (string subject "\t:" (string axis))
          ended (if (or (= (length text) 0) (string/ends-with? text "\n"))
                  text
                  (string text "\n"))
          rows (filter (fn [r]
                         (string/starts-with?
                           (get (get (get r :tokens) 0) :text) "\""))
                       (rows-in ended))
          below (filter (fn [r] (< (key-of r) want)) rows)
          @at (length ended)]
      (if (empty? below)
        (when (not (empty? rows))
          (assign at (line-start ended (get (first rows) :start)))
          (while (and (> at 0) (= (get ended (line-start ended (- at 1))) "#"))
            (assign at (line-start ended (- at 1)))))
        (let [r (fold (fn [a b] (if (< (key-of a) (key-of b)) b a))
                      (first below) below)]
          (assign at (+ (line-end ended (get r :end)) 1))))
      (string (slice ended 0 at) row-text "\n" (slice ended at (length ended)))))

  (defn row-for [r build]
    "The row an unledgered reading becomes: a growth reading is a growth floor
     at the floor the instrument named, and any other a pin at its value. A
     reading adopted on BUILD, a build other than the reference, names it;
     nil adopts a row of the reference build."
    (let [head (string "[" (quote-string (get r :subject)) " :"
                       (string (get r :axis)))
          tail (if (nil? build) "]" (string " :build " (quote-string build) "]"))]
      (if (= (get r :class) :growth)
        (string head " :floor " (led:plain (get r :floor)) " :class :growth"
                tail)
        (string head " " (write-number (get r :value) (or (get r :half) 0)) tail))))

  {:write-number write-number
   :rows-in rows-in
   :move move
   :adopt adopt
   :row-for row-for})
